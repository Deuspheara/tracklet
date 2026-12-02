//! Connections to outside products: connecting them, receiving their webhooks, handing the work
//! to Temporal, and applying what changed. Every connector is found in one registry by its id
//! (ADR 0030); routes take the connector from the address.
//! Everything works without Temporal and without a GitHub App: connections are then off, and the
//! rest of the server is as before.
//!
//! Owns: `Integrations`, `Entry`, `Applier`, `routes`, `webhook_routes`, `admin_routes`,
//! `browser_routes`, `SyncTimes`. Tables: `connections`, `connection_streams`, `connect_states`,
//! `connector_events`, `workflow_outbox`, `sync_dead_letters`, `service_heartbeats`,
//! `operator_alerts`, `team_resources`.
//! Parts: `contract` (what server and worker agree on), `connect` (settings and the connect
//! flow), `listing` (the list of connectors), `resources` (each team's choice), `webhook`,
//! `outbox` (to Temporal), `sync` (applying), `schedule` (how often), `alerts` (telling the
//! operator).
//! Not allowed: workflows (the worker's), or calls to a provider outside `connectors`.
pub mod alerts;
mod connect;
pub mod contract;
mod listing;
pub mod outbox;
pub(crate) mod resources;
mod schedule;
pub mod sync;
mod webhook;

pub use schedule::{Facts, Health, SyncTimes};

use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Router;
use axum::http::StatusCode;
use connectors::{Provider, Registered, github::GitHubApp, standin::StandIn};
use std::collections::BTreeMap;

/// How the server applies what a connector reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applier {
    /// Pull requests and pushes become code links that move issues (`crate::github`).
    CodeLinks,
    /// Nothing is applied: the connector's streams are only listed.
    ListOnly,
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
}

impl Integrations {
    /// Fails when the GitHub App's key cannot be read.
    pub fn new(cfg: &Config) -> anyhow::Result<Self> {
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
        if cfg.stand_in {
            let id = Provider::StandIn;
            let callback = format!("{}/api/web/integrations/{id}/callback", cfg.public_url);
            add(StandIn::new(callback).registered(), Applier::ListOnly);
        }
        Ok(Self {
            connectors,
            temporal: cfg.temporal.as_ref().map(outbox::Temporal::new),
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
}

/// Settings of a workspace's connections (the old API's shape, like the other settings).
pub fn admin_routes() -> Router<AppState> {
    connect::admin_routes()
        .merge(listing::routes())
        .merge(resources::routes())
}

/// Where the provider sends the browser back to.
pub fn browser_routes() -> Router<AppState> {
    connect::browser_routes()
}

/// Settings and webhook together.
pub fn routes() -> Router<AppState> {
    admin_routes().merge(webhook_routes())
}
