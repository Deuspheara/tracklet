//! What lets the phone apps open this server's links: the two files iOS and Android fetch from
//! `/.well-known/` to check that an app and this domain belong together, and the page shown when a
//! phone's sign-in link is opened without the app taking it.
//!
//! The files exist only where the apps are named (`APPLE_APP_IDS`, `ANDROID_APP_CERTS`). iOS and
//! Android then open `SIGN_IN_PATH` and issue and project links in the app, and offer the app saved sign-ins
//! of the domain.
//! Owns: the `/.well-known/` routes, `SIGN_IN_PATH`. Not allowed: database access.
use crate::state::AppState;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};

/// Where a phone's sign-in mail points.
pub const SIGN_IN_PATH: &str = "/auth/app";

/// The links the apps take: signing in from a phone's mail, issues from notification mails, and
/// the browser app's own address of an issue or a project, which people share. Invitations stay in the browser
/// until the apps can accept them.
const APP_PATHS: [&str; 4] = [SIGN_IN_PATH, "/open", "/app/*/issue/*", "/app/*/project/*"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/.well-known/apple-app-site-association", get(apple))
        .route("/.well-known/assetlinks.json", get(android))
}

fn apple_association(apps: &[String]) -> Value {
    let components: Vec<Value> = APP_PATHS.iter().map(|path| json!({ "/": path })).collect();
    json!({
        "applinks": { "details": [{ "appIDs": apps, "components": components }] },
        "webcredentials": { "apps": apps },
    })
}

fn asset_links(apps: &[(String, Vec<String>)]) -> Value {
    apps.iter()
        .map(|(package, fingerprints)| {
            json!({
                "relation": [
                    "delegate_permission/common.handle_all_urls",
                    "delegate_permission/common.get_login_creds",
                ],
                "target": {
                    "namespace": "android_app",
                    "package_name": package,
                    "sha256_cert_fingerprints": fingerprints,
                },
            })
        })
        .collect()
}

async fn apple(State(st): State<AppState>) -> Response {
    if st.cfg.apple_apps.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(apple_association(&st.cfg.apple_apps)).into_response()
}

async fn android(State(st): State<AppState>) -> Response {
    if st.cfg.android_apps.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(asset_links(&st.cfg.android_apps)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn the_files_name_the_configured_apps() {
        let cfg = Config::from_vars(|name| match name {
            "APPLE_APP_IDS" => Some("TEAM123456.app.example".into()),
            "ANDROID_APP_CERTS" => {
                Some("app.example=aa:bb, app.example=cc:dd other=ee:ff broken".into())
            }
            _ => None,
        });
        let apple = apple_association(&cfg.apple_apps);
        assert_eq!(
            apple["applinks"]["details"][0]["appIDs"],
            json!(["TEAM123456.app.example"])
        );
        assert_eq!(
            apple["applinks"]["details"][0]["components"],
            json!([
                { "/": "/auth/app" }, { "/": "/open" },
                { "/": "/app/*/issue/*" }, { "/": "/app/*/project/*" },
            ])
        );
        assert_eq!(
            apple["webcredentials"]["apps"],
            json!(["TEAM123456.app.example"])
        );
        let android = asset_links(&cfg.android_apps);
        assert_eq!(android.as_array().unwrap().len(), 2);
        assert_eq!(
            android[0]["target"]["sha256_cert_fingerprints"],
            json!(["AA:BB", "CC:DD"])
        );
        assert_eq!(android[1]["target"]["package_name"], "other");
    }
}
