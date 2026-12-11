//! The GitHub App's settings (`GITHUB_APP_*`).
//!
//! Owns: reading them from the environment. Must not: call GitHub.
use super::vars::decoded;

/// The app's settings from `GITHUB_APP_*`; `None` unless any of them is set.
pub(super) fn github_app(
    var: &impl Fn(&str) -> Option<String>,
) -> Option<connectors::github::Settings> {
    let value = |name: &str| var(name).unwrap_or_default();
    let names = [
        "GITHUB_APP_ID",
        "GITHUB_APP_SLUG",
        "GITHUB_APP_PRIVATE_KEY",
        "GITHUB_APP_WEBHOOK_SECRET",
        "GITHUB_APP_CLIENT_ID",
        "GITHUB_APP_CLIENT_SECRET",
    ];
    if names.iter().all(|name| var(name).is_none()) {
        return None;
    }
    Some(connectors::github::Settings {
        app_id: value("GITHUB_APP_ID"),
        slug: value("GITHUB_APP_SLUG"),
        private_key: var("GITHUB_APP_PRIVATE_KEY")
            .map(|key| decoded("GITHUB_APP_PRIVATE_KEY", &key))
            .unwrap_or_default(),
        webhook_secret: value("GITHUB_APP_WEBHOOK_SECRET"),
        client_id: value("GITHUB_APP_CLIENT_ID"),
        client_secret: value("GITHUB_APP_CLIENT_SECRET"),
        api_url: var("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".into()),
        web_url: var("GITHUB_WEB_URL").unwrap_or_else(|| "https://github.com".into()),
    })
}
