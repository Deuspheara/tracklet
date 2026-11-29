//! Connections to outside products: connecting them, receiving their webhooks, handing the work
//! to Temporal, and applying what changed.
//! Everything works without Temporal and without a GitHub App: connections are then off, and the
//! rest of the server is as before.
//!
//! Owns: `Integrations`, `routes`, `webhook_routes`, `admin_routes`, `browser_routes`,
//! `SyncTimes`. Tables: `connections`, `connection_streams`, `connect_states`,
//! `connector_events`, `workflow_outbox`, `sync_dead_letters`, `service_heartbeats`,
//! `operator_alerts`.
//! Parts: `contract` (what server and worker agree on), `connect` (settings and the connect
//! flow), `webhook`, `outbox` (to Temporal), `sync` (applying), `schedule` (how often),
//! `alerts` (telling the operator).
//! Not allowed: workflows (the worker's), or calls to a provider outside `connectors`.
pub mod alerts;
mod connect;
pub mod contract;
pub mod outbox;
mod schedule;
pub mod sync;
mod webhook;

pub use schedule::{Facts, Health, SyncTimes};

use crate::config::Config;
use crate::state::AppState;
use axum::Router;
use connectors::{ConnectorGateway, github::GitHubApp};
use std::sync::Arc;

/// What connections need, where the server was given it.
pub struct Integrations {
    pub github: Option<Arc<dyn ConnectorGateway>>,
    pub temporal: Option<outbox::Temporal>,
}

impl Integrations {
    /// Fails when the GitHub App's key cannot be read.
    pub fn new(cfg: &Config) -> anyhow::Result<Self> {
        let github = match &cfg.github_app {
            Some(settings) => {
                let app = GitHubApp::new(settings.clone())
                    .map_err(|e| anyhow::anyhow!("GITHUB_APP_PRIVATE_KEY: {e}"))?;
                Some(Arc::new(app) as Arc<dyn ConnectorGateway>)
            }
            None => None,
        };
        Ok(Self {
            github,
            temporal: cfg.temporal.as_ref().map(outbox::Temporal::new),
        })
    }
}

/// The app's webhook: the part that may face the internet.
pub fn webhook_routes() -> Router<AppState> {
    webhook::routes()
}

/// Settings of a workspace's connections (the old API's shape, like the other settings).
pub fn admin_routes() -> Router<AppState> {
    connect::admin_routes()
}

/// Where the provider sends the browser back to.
pub fn browser_routes() -> Router<AppState> {
    connect::browser_routes()
}

/// Settings and webhook together.
pub fn routes() -> Router<AppState> {
    admin_routes().merge(webhook_routes())
}
