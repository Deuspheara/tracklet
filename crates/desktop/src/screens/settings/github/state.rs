//! State of the GitHub settings page: what the server last answered of the webhook and of the
//! GitHub App.
//!
//! Owns: `GithubSettings`. Entry points: `GithubSettings::current`.
//! Not allowed: rendering or requests (`actions`).
use super::Remote;
use crate::services::api_github::{GithubStatus, GithubTeam};
use crate::services::api_github_app::GithubApp;
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Default)]
pub struct GithubSettings {
    /// At most one answer: the connection of this workspace.
    pub status: Remote<GithubStatus>,
    /// At most one answer: the app's connections.
    pub app: Remote<GithubApp>,
    /// Connections whose repositories are listed.
    pub listed: BTreeSet<Uuid>,
    /// Connections a sync was asked for and not answered yet.
    pub pending: BTreeSet<Uuid>,
    /// Counts visits: the refreshing of an earlier visit stops.
    pub visit: u64,
    /// Tests point the page at a stand-in server.
    #[cfg(test)]
    pub api: Option<crate::api_client::ApiClient>,
}

impl GithubSettings {
    /// The connection as last loaded.
    pub fn current(&self) -> Option<&GithubStatus> {
        self.status.items.first()
    }

    /// The app, where there is anything to show of it.
    pub fn current_app(&self) -> Option<&GithubApp> {
        self.app.items.first().filter(|a| a.present())
    }

    /// The team rules, which are the workspace's whichever way GitHub reaches it: none while
    /// it does not.
    pub fn teams(&self) -> &[GithubTeam] {
        match (self.current(), self.current_app()) {
            (Some(s), _) if s.connected => &s.teams,
            (_, Some(a)) if !a.connections.is_empty() => &a.teams,
            _ => &[],
        }
    }
}
