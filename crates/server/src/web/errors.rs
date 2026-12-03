//! Error reports of the browser app (the Sentry plan, section 1).
//!
//! `GET /error-reporting` tells the page where to report (`SENTRY_WEB_DSN`), so that no DSN is
//! built into the bundle; without one the page loads no reporter at all. The page sends its
//! reports to `POST /errors` (Sentry's "tunnel"), which passes them on to that one project only:
//! the page's security policy stays `connect-src 'self'`, and Sentry sees this server's address
//! instead of the visitor's. No session is needed, so the sign-in page reports too; reports are
//! counted per client address. What a report may hold is the page's business
//! (`apps/web/src/features/error-reporting`); this end only refuses what is not for the project.
//! Owns: those two routes.
use super::session::FromApp;
use crate::config::WebDsn;
use crate::throttle::{self, ClientIp};
use crate::{error::*, state::*};
use axum::{
    Json,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, HeaderName, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// The largest report passed on. Reports carry no attachments; a deep stack is a few kilobytes.
const MAX_BYTES: usize = 100 * 1024;
/// Reports accepted from one address in an hour. The page itself sends at most ten of a kind.
const PER_HOUR: u32 = 60;
/// What Sentry says of its own limits, passed back so the page waits.
const RATE_HEADERS: [&str; 2] = ["x-sentry-rate-limits", "retry-after"];

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(error_reporting))
        // Spoken to by Sentry's SDK, not by the generated client.
        .route("/errors", post(tunnel))
}

#[derive(Serialize, ToSchema)]
pub struct ErrorReporting {
    /// The Sentry DSN to report to; absent: report nothing.
    pub dsn: Option<String>,
    /// The environment reports are filed under (`production` on the production server).
    pub environment: String,
}

/// Where the page reports its errors, if anywhere.
#[utoipa::path(get, path = "/error-reporting", operation_id = "errorReporting",
    responses((status = 200, body = ErrorReporting)))]
async fn error_reporting(State(st): State<AppState>) -> Json<ErrorReporting> {
    Json(ErrorReporting {
        dsn: st.cfg.web_dsn.as_ref().map(|d| d.dsn.clone()),
        environment: st.cfg.sentry_environment.clone(),
    })
}

/// The first line of an envelope.
#[derive(Deserialize)]
struct EnvelopeHeader {
    dsn: Option<String>,
}

/// Pass one report (a Sentry envelope) on to the web project.
async fn tunnel(
    State(st): State<AppState>,
    _: FromApp,
    ClientIp(ip): ClientIp,
    body: Body,
) -> ApiResult<Response> {
    let Some(project) = st.cfg.web_dsn.as_ref() else {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "error reporting is off".into(),
        ));
    };
    let body = axum::body::to_bytes(body, MAX_BYTES)
        .await
        .map_err(|_| ApiError(StatusCode::PAYLOAD_TOO_LARGE, "report too large".into()))?;
    if !for_project(&body, project) {
        return Err(ApiError::bad("not a report for this server's project"));
    }
    throttle::allow_per(&st, &format!("errors:ip:{ip}"), PER_HOUR, 3600).await?;
    let sent = st
        .http
        .post(&project.envelope_url)
        .header(header::CONTENT_TYPE, "application/x-sentry-envelope")
        .timeout(Duration::from_secs(10))
        .body(body)
        .send()
        .await;
    let answer = match sent {
        Ok(r) if r.status().is_success() => StatusCode::OK,
        Ok(r) if r.status() == StatusCode::TOO_MANY_REQUESTS => {
            return Ok((StatusCode::TOO_MANY_REQUESTS, limits(r.headers())).into_response());
        }
        Ok(r) => {
            tracing::warn!(status = %r.status(), "Sentry refused a report of the web app");
            StatusCode::BAD_GATEWAY
        }
        Err(e) => {
            tracing::warn!(error = %e, "Sentry could not be reached with a report of the web app");
            StatusCode::BAD_GATEWAY
        }
    };
    Ok(answer.into_response())
}

/// Whether the envelope names this server's project: its header's DSN, read the way the
/// server's own is, must give the same address.
fn for_project(body: &Bytes, project: &WebDsn) -> bool {
    let first = body.split(|b| *b == b'\n').next().unwrap_or_default();
    serde_json::from_slice::<EnvelopeHeader>(first)
        .ok()
        .and_then(|h| h.dsn)
        .and_then(|dsn| WebDsn::parse(&dsn).ok())
        .is_some_and(|dsn| dsn.envelope_url == project.envelope_url)
}

/// Sentry's rate-limit headers, to pass back.
fn limits(from: &HeaderMap) -> HeaderMap {
    let mut out = HeaderMap::new();
    for name in RATE_HEADERS {
        if let Some(value) = from.get(name) {
            out.insert(HeaderName::from_static(name), value.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_envelopes_for_the_project_pass() {
        let project = WebDsn::parse("https://key@o1.ingest.de.sentry.io/42").unwrap();
        let envelope =
            |header: &str| Bytes::from(format!("{header}\n{{\"type\":\"event\"}}\n{{}}"));
        assert!(for_project(
            &envelope(r#"{"dsn":"https://key@o1.ingest.de.sentry.io/42","event_id":"x"}"#),
            &project
        ));
        for other in [
            r#"{"dsn":"https://key@o1.ingest.de.sentry.io/43"}"#,
            r#"{"dsn":"https://other@o1.ingest.de.sentry.io/42"}"#,
            r#"{"dsn":"https://key@evil.example/42"}"#,
            r#"{"event_id":"x"}"#,
            "not json",
            "",
        ] {
            assert!(!for_project(&envelope(other), &project), "{other}");
        }
    }
}
