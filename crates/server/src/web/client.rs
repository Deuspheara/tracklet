//! The versions of the installed apps this server still answers (ADR 0024).
//!
//! An installed app says what it is in `x-tracklet-client`, as `ios/1.4.0`. Below the lowest
//! version set for its system it is answered 426 and asks to be updated. A request without the
//! header is a browser's, which is always as new as the server, and is never refused.
//! Owns: `check`.
use crate::config::{AppVersion, MinApps};
use crate::{error::ApiError, state::AppState};
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

const CLIENT_HEADER: &str = "x-tracklet-client";

pub async fn check(State(st): State<AppState>, request: Request, next: Next) -> Response {
    let said = request
        .headers()
        .get(CLIENT_HEADER)
        .and_then(|v| v.to_str().ok());
    if said.is_some_and(|said| outdated(said, &st.cfg.min_apps)) {
        return ApiError(StatusCode::UPGRADE_REQUIRED, "update required".into()).into_response();
    }
    next.run(request).await
}

/// Whether the app saying `said` is older than its system's lowest version. What cannot be read
/// is let through: a mistake here must not shut every phone out.
fn outdated(said: &str, min: &MinApps) -> bool {
    let Some((system, version)) = said.split_once('/') else {
        return false;
    };
    let lowest = match system {
        "ios" => &min.ios,
        "android" => &min.android,
        _ => return false,
    };
    match (AppVersion::parse(version), lowest) {
        (Some(version), Some(lowest)) => version < *lowest,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_older_app_of_a_system_with_a_minimum_is_refused() {
        let min = MinApps {
            ios: AppVersion::parse("1.2"),
            android: None,
        };
        for old in ["ios/1.1.9", "ios/0.9", "ios/1"] {
            assert!(outdated(old, &min), "{old}");
        }
        for fine in [
            "ios/1.2",
            "ios/1.2.0",
            "ios/1.10.0",
            "ios/2",
            "android/0.1",
            "watch/0.1",
            "ios/next",
            "ios",
            "",
        ] {
            assert!(!outdated(fine, &min), "{fine}");
        }
    }
}
