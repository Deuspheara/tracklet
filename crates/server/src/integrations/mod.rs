//! Connections to outside products: connecting them, receiving their webhooks, handing the work
//! to Temporal, and applying what changed. Every connector is found in one registry by its id
//! (ADR 0030); routes take the connector from the address.
//! Everything works without Temporal, a GitHub App or GitLab's settings: connections are then off,
//! and the rest of the server is as before. Tokens of OAuth connectors are kept in the vault
//! (`crate::vault`, ADR 0031).
//!
//! Owns: `Integrations`, `Entry`, `Applier`, `release`, `routes`, `webhook_routes`, `admin_routes`,
//! `browser_routes`, `deliver_chat`, `SyncTimes`. Tables: `connections`, `connection_streams`, `connect_states`,
//! `connector_events`, `workflow_outbox`, `sync_dead_letters`, `service_heartbeats`,
//! `operator_alerts`, `team_resources`, `connector_tokens` (through `vault`).
//! Parts: `contract` (what server and worker agree on), `connect` (settings and the connect
//! flow), `listing` (the list of connectors), `resources` (each team's choice), `webhook`,
//! `outbox` (to Temporal), `sync` (applying), `schedule` (how often), `alerts` (telling the
//! operator), `slack` and `sentry` (ADR 0032), `teams` (ADR 0035).
//! Not allowed: workflows (the worker's), or calls to a provider outside `connectors`.
pub mod alerts;
mod connect;
pub mod contract;
mod listing;
pub mod outbox;
pub(crate) mod resources;
mod schedule;
pub mod sentry;
pub mod slack;
pub mod sync;
pub mod teams;
mod webhook;

pub use connect::{allow, connect_with_token, release};
pub use schedule::{Facts, Health, SyncTimes};

use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Router;
use axum::http::StatusCode;
use connectors::{Provider, Registered, github::GitHubApp, gitlab::GitLab, standin::StandIn};
use std::collections::BTreeMap;

/// How the server applies what a connector reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applier {
    /// Pull requests (merge requests) and pushes become code links that move issues, by the
    /// workspace's code-review rules (`crate::github`): GitHub and GitLab.
    CodeLinks,
    /// Nothing is applied: the connector's streams are only listed.
    ListOnly,
    /// Sentry's deliveries: the Sentry issue is read again and the Tracklet issue made from it
    /// follows its status (ADR 0032); an issue alert with Tracklet's action makes one (TRK-191).
    SentryIssues,
}

/// One connector on this server.
pub struct Entry {
    pub connector: Registered,
    pub applier: Applier,
}

/// What connections need, where the server was given it.
pub struct Integrations {
    /// By id, in the order the screens list them.
    pub connectors: BTreeMap<String, Entry>,
    pub temporal: Option<outbox::Temporal>,
    /// Where tokens are kept, when the server has the vault's keys (ADR 0031).
    pub vault: Option<std::sync::Arc<crate::vault::Vault>>,
    /// Slack, with what only it does (posting, previews, forms), when configured.
    pub slack: Option<std::sync::Arc<connectors::slack::Slack>>,
    /// The signing secret Slack's requests are checked with.
    pub slack_signing: Option<connectors::Secret>,
    /// Sentry, with what only it does (statuses, issue links), when configured.
    pub sentry: Option<std::sync::Arc<connectors::sentry::Sentry>>,
    /// The Teams bot (ADR 0035), when configured.
    pub teams: Option<std::sync::Arc<connectors::teams::Teams>>,
}

impl Integrations {
    /// Fails when the GitHub App's key or GitLab's address cannot be read.
    pub fn new(cfg: &Config, pg: sqlx::PgPool) -> anyhow::Result<Self> {
        let vault = cfg
            .vault_keys
            .clone()
            .map(|keys| std::sync::Arc::new(crate::vault::Vault::new(pg, keys)));
        let github = match &cfg.github_app {
            Some(settings) => {
                let app = GitHubApp::new(settings.clone())
                    .map_err(|e| anyhow::anyhow!("GITHUB_APP_PRIVATE_KEY: {e}"))?;
                connectors::github::registered(app)
            }
            // Known without the app: connections made before are shown and can be forgotten.
            None => Registered::bare(connectors::github::description()),
        };
        let mut connectors = BTreeMap::new();
        let mut add = |connector: Registered, applier| {
            let id = connector.id().to_string();
            connectors.insert(id, Entry { connector, applier });
        };
        add(github, Applier::CodeLinks);
        let gitlab = match (&cfg.gitlab, &vault, &cfg.secret_key) {
            (Some(g), Some(vault), Some(key)) => {
                let id = Provider::Gitlab;
                let hooks = cfg.webhook_public_url.as_deref().unwrap_or(&cfg.public_url);
                let settings = connectors::gitlab::Settings {
                    url: g.url.clone(),
                    client_id: g.client_id.clone(),
                    client_secret: connectors::Secret::new(g.client_secret.clone()),
                    callback: format!("{}/api/web/integrations/{id}/callback", cfg.public_url),
                    hook_url: format!("{hooks}/webhooks/connectors/{id}"),
                    hook_key: connectors::Secret::new(key.clone()),
                    unsigned_hooks: g.unsigned_hooks,
                    token_url: g.token_url.clone(),
                };
                let store: std::sync::Arc<dyn connectors::TokenStore> = vault.clone();
                let gitlab =
                    GitLab::new(settings, store).map_err(|e| anyhow::anyhow!("GITLAB_URL: {e}"))?;
                connectors::gitlab::registered(gitlab)
            }
            _ => Registered::bare(connectors::gitlab::description()),
        };
        add(gitlab, Applier::CodeLinks);
        let store = |v: &std::sync::Arc<crate::vault::Vault>| {
            let s: std::sync::Arc<dyn connectors::TokenStore> = v.clone();
            s
        };
        let mut slack_handle = None;
        let slack = match (&cfg.slack, &vault) {
            (Some(c), Some(vault)) => {
                anyhow::ensure!(
                    !c.client_secret.is_empty() && !c.signing_secret.is_empty(),
                    "SLACK_CLIENT_SECRET and SLACK_SIGNING_SECRET are needed with SLACK_CLIENT_ID"
                );
                let settings = connectors::slack::Settings {
                    api_url: c.api_url.clone(),
                    web_url: c.web_url.clone(),
                    client_id: c.client_id.clone(),
                    client_secret: connectors::Secret::new(c.client_secret.clone()),
                    app_id: c.app_id.clone(),
                    callback: format!("{}/api/web/integrations/slack/callback", cfg.public_url),
                    identity_callback: format!(
                        "{}/api/web/integrations/slack/identity/callback",
                        cfg.public_url
                    ),
                };
                let slack = std::sync::Arc::new(
                    connectors::slack::Slack::new(settings, store(vault))
                        .map_err(|e| anyhow::anyhow!("SLACK_*: {e}"))?,
                );
                slack_handle = Some(slack.clone());
                let mut r = Registered::bare(connectors::slack::description());
                r.connect = Some(slack.clone());
                r.sync = Some(slack);
                r
            }
            _ => Registered::bare(connectors::slack::description()),
        };
        add(slack, Applier::ListOnly);
        let mut sentry_handle = None;
        let sentry = match (&cfg.sentry, &vault) {
            (Some(c), Some(vault)) => {
                anyhow::ensure!(
                    !c.client_secret.is_empty(),
                    "SENTRY_CLIENT_SECRET is needed with SENTRY_CLIENT_ID"
                );
                let settings = connectors::sentry::Settings {
                    url: c.url.clone(),
                    client_id: c.client_id.clone(),
                    client_secret: connectors::Secret::new(c.client_secret.clone()),
                    slug: c.slug.clone(),
                    link_url: c.link_url.clone(),
                    regions: c.regions.clone(),
                };
                let sentry = std::sync::Arc::new(
                    connectors::sentry::Sentry::new(settings, store(vault))
                        .map_err(|e| anyhow::anyhow!("SENTRY_*: {e}"))?,
                );
                sentry_handle = Some(sentry.clone());
                let mut r = Registered::bare(connectors::sentry::description());
                r.connect = Some(sentry.clone());
                r.sync = Some(sentry.clone());
                r.webhook = Some(sentry);
                r
            }
            _ => Registered::bare(connectors::sentry::description()),
        };
        add(sentry, Applier::SentryIssues);
        let mut teams_handle = None;
        let teams = match &cfg.teams {
            Some(c) => {
                anyhow::ensure!(
                    !c.app_secret.is_empty() && !c.tenant_id.is_empty(),
                    "TEAMS_APP_SECRET and TEAMS_TENANT_ID are needed with TEAMS_APP_ID"
                );
                let settings = connectors::teams::Settings {
                    login_url: c.login_url.clone(),
                    openid_url: c.openid_url.clone(),
                    app_id: c.app_id.clone(),
                    app_secret: connectors::Secret::new(c.app_secret.clone()),
                    tenant_id: c.tenant_id.clone(),
                    callback: format!("{}/api/web/integrations/teams/callback", cfg.public_url),
                    stand_in: c.stand_in,
                };
                let teams = std::sync::Arc::new(
                    connectors::teams::Teams::new(settings)
                        .map_err(|e| anyhow::anyhow!("TEAMS_*: {e}"))?,
                );
                teams_handle = Some(teams.clone());
                connectors::teams::registered(teams)
            }
            None => Registered::bare(connectors::teams::description()),
        };
        // Nothing is read from Teams: the channels its requests tell of are only listed.
        add(teams, Applier::ListOnly);
        if cfg.stand_in {
            let id = Provider::StandIn;
            let callback = format!("{}/api/web/integrations/{id}/callback", cfg.public_url);
            add(StandIn::new(callback).registered(), Applier::ListOnly);
        }
        Ok(Self {
            connectors,
            temporal: cfg.temporal.as_ref().map(outbox::Temporal::new),
            vault,
            slack_signing: slack_handle
                .as_ref()
                .and(cfg.slack.as_ref())
                .map(|c| connectors::Secret::new(c.signing_secret.clone())),
            slack: slack_handle,
            sentry: sentry_handle,
            teams: teams_handle,
        })
    }

    pub fn get(&self, provider: &str) -> Option<&Entry> {
        self.connectors.get(provider)
    }

    /// GitHub's entry: always registered.
    pub fn github(&self) -> &Registered {
        &self.connectors[Provider::Github.name()].connector
    }

    /// The entry of a connector named in an address.
    pub(crate) fn find(&self, provider: &str) -> ApiResult<&Entry> {
        self.get(provider)
            .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "no such connector".into()))
    }
}

/// The webhooks of connectors: the part that may face the internet.
pub fn webhook_routes() -> Router<AppState> {
    webhook::routes()
        .merge(slack::routes())
        .merge(sentry::routes())
        .merge(teams::routes())
}

/// Post one queued delivery of a `chat` row through its connection's product: `Ok(status)` like
/// an address's answer (2xx taken), `Err` why not.
pub(crate) async fn deliver_chat(
    st: &AppState,
    ws: uuid::Uuid,
    connection: Option<uuid::Uuid>,
    team_id: Option<uuid::Uuid>,
    channel: &str,
    body: &serde_json::Value,
) -> Result<u16, String> {
    let connection = connection.ok_or("no connection")?;
    let provider: Option<String> =
        sqlx::query_scalar("SELECT provider FROM connections WHERE id = $1 AND workspace_id = $2")
            .bind(connection)
            .bind(ws)
            .fetch_optional(&st.pg)
            .await
            .map_err(|_| "the database did not answer".to_string())?;
    match provider.as_deref() {
        Some("teams") => teams::deliver(st, ws, connection, team_id, channel, body).await,
        Some(_) => slack::notify::deliver(st, ws, Some(connection), team_id, channel, body).await,
        None => Err("the connection is gone".into()),
    }
}

/// Settings of a workspace's connections (the old API's shape, like the other settings).
pub fn admin_routes() -> Router<AppState> {
    connect::admin_routes()
        .merge(listing::routes())
        .merge(resources::routes())
        .merge(slack::link::person_routes())
}

/// Where the provider sends the browser back to.
pub fn browser_routes() -> Router<AppState> {
    connect::browser_routes().merge(slack::browser_routes())
}

/// Settings and webhook together.
pub fn routes() -> Router<AppState> {
    admin_routes().merge(webhook_routes())
}
