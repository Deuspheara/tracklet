//! State of the connections pages: the list of connectors, which one is open, and what the
//! server last answered of it.
//!
//! Owns: `ConnectionsSettings`. Entry points: `ConnectionsSettings::{current, opened}`.
//! Not allowed: rendering or requests (`actions`).
use super::Remote;
use crate::services::api_connectors::{ConnectorStatus, ConnectorSummary};
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Default)]
pub struct ConnectionsSettings {
    /// Every connector the server knows.
    pub list: Remote<ConnectorSummary>,
    /// The connector whose screen is shown; none: the list.
    pub open: Option<String>,
    /// At most one answer: the open connector's connections and choices.
    pub status: Remote<ConnectorStatus>,
    /// Connections whose resources are listed.
    pub listed: BTreeSet<Uuid>,
    /// Connections a sync was asked for and not answered yet.
    pub pending: BTreeSet<Uuid>,
    /// Counts visits: the refreshing of an earlier visit stops.
    pub visit: u64,
    /// Tests point the page at a stand-in server.
    #[cfg(test)]
    pub api: Option<crate::api_client::ApiClient>,
}

impl ConnectionsSettings {
    /// The open connector's status, once it answered for that connector.
    pub fn current(&self) -> Option<&ConnectorStatus> {
        let open = self.open.as_deref()?;
        self.status.items.first().filter(|s| s.info.id == open)
    }

    /// The open connector as the list describes it, before its own answer comes.
    pub fn opened(&self) -> Option<&ConnectorSummary> {
        let open = self.open.as_deref()?;
        self.list.items.iter().find(|c| c.info.id == open)
    }
}
