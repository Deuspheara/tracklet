//! The server's Slack app (`SLACK_*`).
//!
//! Owns: `SlackConfig` and its reading. Must not: call Slack.

/// The server's Slack app (ADR 0032).
#[derive(Clone)]
pub struct SlackConfig {
    pub client_id: String,
    pub client_secret: String,
    pub signing_secret: String,
    pub app_id: String,
    /// `SLACK_API_URL`, `SLACK_WEB_URL`: a stand-in's addresses, taken only with
    /// `CONNECTOR_STAND_IN=1`; Slack's own otherwise.
    pub api_url: String,
    pub web_url: String,
}

impl std::fmt::Debug for SlackConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlackConfig")
            .field("client_id", &self.client_id)
            .field("app_id", &self.app_id)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

pub(super) fn slack(var: &impl Fn(&str) -> Option<String>, stand_in: bool) -> Option<SlackConfig> {
    let id = var("SLACK_CLIENT_ID")?;
    let address = |k: &str, default: &str| {
        var(k)
            .filter(|_| stand_in)
            .unwrap_or_else(|| default.into())
    };
    Some(SlackConfig {
        client_id: id,
        client_secret: var("SLACK_CLIENT_SECRET").unwrap_or_default(),
        signing_secret: var("SLACK_SIGNING_SECRET").unwrap_or_default(),
        app_id: var("SLACK_APP_ID").unwrap_or_default(),
        api_url: address("SLACK_API_URL", "https://slack.com/api"),
        web_url: address("SLACK_WEB_URL", "https://slack.com"),
    })
}
