//! State of the webhooks settings page: what the server last answered.
//!
//! Owns: `WebhookSettings`. Entry points: `WebhookSettings::current`.
//! Not allowed: rendering or requests (`actions`).
use super::Remote;
use crate::services::api_webhooks::{Webhook, WebhookList};
use uuid::Uuid;

#[derive(Default)]
pub struct WebhookSettings {
    /// At most one answer: the webhooks of this workspace.
    pub list: Remote<WebhookList>,
    /// Tests point the page at a stand-in server.
    #[cfg(test)]
    pub api: Option<crate::api_client::ApiClient>,
}

impl WebhookSettings {
    /// The list as last loaded.
    pub fn current(&self) -> Option<&WebhookList> {
        self.list.items.first()
    }

    /// One webhook of the list.
    pub fn hook(&self, id: Uuid) -> Option<&Webhook> {
        self.current()?.hooks.iter().find(|h| h.id == id)
    }
}
