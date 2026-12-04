//! State of the "Connect agents" page: the tool shown, what the key may do and the key just made.
//!
//! Owns: `ConnectSettings`, `ConnectKey`. Entry points: `ConnectSettings::forget_key`.
//! Not allowed: rendering or requests (`actions`). A key lives here only until the page is left.
use crate::data::McpClient;

/// A key made on this page.
pub struct ConnectKey {
    /// What it is called, and so what its agent is called.
    pub name: String,
    pub secret: String,
    /// It acts as an agent of its own, not as the person.
    pub agent: bool,
}

#[derive(Default)]
pub struct ConnectSettings {
    pub client: McpClient,
    /// The key acts as the person (admins choose; everyone else always does).
    pub as_me: bool,
    pub read_only: bool,
    pub key: Option<ConnectKey>,
    pub busy: bool,
    pub error: Option<String>,
    /// Counts the choices made, so an answer for earlier ones is dropped.
    pub round: u64,
    /// The name last suggested for the next key: replaced when another tool is chosen, unlike
    /// one the person typed.
    pub suggested: String,
}

impl ConnectSettings {
    /// Drop the key and what was said about making it.
    pub fn forget_key(&mut self) {
        self.key = None;
        self.error = None;
        self.busy = false;
        self.round += 1;
    }
}
