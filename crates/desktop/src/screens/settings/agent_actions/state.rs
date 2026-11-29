//! State of the agent actions page: what the server last answered, the run opened, and the
//! requests under way.
//!
//! Owns: `AgentActions`. Entry points: `AgentActions::current`.
//! Not allowed: rendering or requests (`actions`).
use super::Remote;
use crate::services::api_ai::{AgentOverview, RunDetail};
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Default)]
pub struct AgentActions {
    /// At most one answer: the workspace as the person may see it.
    pub overview: Remote<AgentOverview>,
    /// The run whose details are open.
    pub open: Option<Uuid>,
    /// Its details as last answered.
    pub detail: Remote<RunDetail>,
    /// Approvals, calls and runs a request is under way for: their buttons wait.
    pub pending: BTreeSet<Uuid>,
    /// A run is being started.
    pub starting: bool,
    /// Why the last start was refused.
    pub start_error: Option<String>,
    /// Counts visits: the refreshing of an earlier visit stops.
    pub visit: u64,
    /// Tests point the page at a stand-in server.
    #[cfg(test)]
    pub api: Option<crate::api_client::ApiClient>,
}

impl AgentActions {
    /// The page as last loaded.
    pub fn current(&self) -> Option<&AgentOverview> {
        self.overview.items.first()
    }

    /// Something may still move on its own: look again soon.
    pub fn moving(&self) -> bool {
        self.current()
            .is_some_and(|o| o.runs.iter().any(|r| r.going()))
    }
}
