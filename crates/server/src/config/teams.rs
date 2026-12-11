//! The server's Teams bot (`TEAMS_*`).
//!
//! Owns: `TeamsConfig` and its reading. Must not: call Microsoft.

/// The server's Teams bot (ADR 0035): an Entra app registration and an Azure Bot of the
/// operator's tenant.
#[derive(Clone)]
pub struct TeamsConfig {
    pub app_id: String,
    pub app_secret: String,
    pub tenant_id: String,
    /// `TEAMS_LOGIN_URL`, `TEAMS_OPENID_URL`: a stand-in's addresses, taken only with
    /// `CONNECTOR_STAND_IN=1`; Microsoft's own otherwise.
    pub login_url: String,
    pub openid_url: String,
    /// `CONNECTOR_STAND_IN=1`: any `serviceUrl` is taken (a stand-in's), never in production.
    pub stand_in: bool,
}

impl std::fmt::Debug for TeamsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TeamsConfig")
            .field("app_id", &self.app_id)
            .field("tenant_id", &self.tenant_id)
            .field("login_url", &self.login_url)
            .finish_non_exhaustive()
    }
}

pub(super) fn teams(var: &impl Fn(&str) -> Option<String>, stand_in: bool) -> Option<TeamsConfig> {
    let id = var("TEAMS_APP_ID")?;
    let address = |k: &str, default: &str| {
        var(k)
            .filter(|_| stand_in)
            .unwrap_or_else(|| default.into())
    };
    Some(TeamsConfig {
        app_id: id.trim().to_string(),
        app_secret: var("TEAMS_APP_SECRET").unwrap_or_default(),
        tenant_id: var("TEAMS_TENANT_ID")
            .map(|t| t.trim().to_string())
            .unwrap_or_default(),
        login_url: address("TEAMS_LOGIN_URL", "https://login.microsoftonline.com"),
        openid_url: address(
            "TEAMS_OPENID_URL",
            "https://login.botframework.com/v1/.well-known/openidconfiguration",
        ),
        stand_in,
    })
}
