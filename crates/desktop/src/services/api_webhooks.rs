//! The outgoing webhook endpoints (`crates/server/src/outgoing/admin.rs`): the registered
//! addresses with how their deliveries go, add, change, new secret, test and removal.
//!
//! Owns: `Webhook`, `WebhookList`, `WebhookSecret`, `WEBHOOK_EVENTS` and the matching
//! `ApiClient` methods. A secret arrives only in the answer that created it and is never written
//! to disk.
//! Not allowed: rendering.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use uuid::Uuid;

/// What a webhook can ask for: the server's name and the app's.
pub const WEBHOOK_EVENTS: [(&str, i18n::Msg); 3] = [
    ("issue", i18n::MAC_SERVICES_ISSUES),
    ("comment", i18n::MAC_SERVICES_COMMENTS),
    ("project", i18n::MAC_SERVICES_PROJECTS),
];

/// The latest attempt of a webhook.
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt {
    /// When, unix ms.
    pub at: i64,
    pub outcome: String,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Webhook {
    pub id: Uuid,
    pub url: String,
    /// In `WEBHOOK_EVENTS` order.
    pub events: [bool; 3],
    pub enabled: bool,
    /// Nothing is sent once its creator stops administering the workspace.
    pub creator_is_admin: bool,
    pub waiting: i64,
    pub failed: i64,
    pub latest: Option<Attempt>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct WebhookList {
    /// The server has the key signing secrets are made from.
    pub configured: bool,
    pub hooks: Vec<Webhook>,
}

/// A new signing secret, shown once.
#[derive(Clone, PartialEq)]
pub struct WebhookSecret(pub String);

impl std::fmt::Debug for WebhookSecret {
    /// Never prints the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebhookSecret(..)")
    }
}

/// The names of the chosen events, as the server takes them.
fn names(events: [bool; 3]) -> Vec<&'static str> {
    WEBHOOK_EVENTS
        .iter()
        .zip(events)
        .filter_map(|((name, _), on)| on.then_some(*name))
        .collect()
}

fn parse_hook(v: &Value) -> Option<Webhook> {
    let asked = v["events"].as_array()?;
    let latest = &v["latest"];
    Some(Webhook {
        id: v["id"].as_str()?.parse().ok()?,
        url: v["url"].as_str()?.into(),
        events: WEBHOOK_EVENTS.map(|(name, _)| asked.iter().any(|e| e == name)),
        enabled: v["enabled"].as_bool()?,
        creator_is_admin: v["creator_is_admin"].as_bool().unwrap_or(true),
        waiting: v["waiting"].as_i64().unwrap_or(0),
        failed: v["failed"].as_i64().unwrap_or(0),
        latest: latest["outcome"].as_str().map(|outcome| Attempt {
            at: latest["at"].as_i64().unwrap_or(0),
            outcome: outcome.into(),
            ok: latest["ok"].as_bool().unwrap_or(false),
        }),
    })
}

fn parse_list(v: &Value) -> Option<WebhookList> {
    Some(WebhookList {
        configured: v["configured"].as_bool()?,
        hooks: v["webhooks"]
            .as_array()?
            .iter()
            .filter_map(parse_hook)
            .collect(),
    })
}

fn parse_secret(v: &Value) -> Option<WebhookSecret> {
    Some(WebhookSecret(v["secret"].as_str()?.into()))
}

impl ApiClient {
    fn hooks(&self, tail: &str) -> String {
        format!("/workspaces/{}/webhooks{tail}", self.workspace)
    }

    /// `GET /workspaces/{id}/webhooks`.
    pub fn webhooks(&self) -> impl Future<Output = Result<WebhookList, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me.call(Method::GET, me.hooks(""), None).await?;
            parse_list(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// Register an address (`POST .../webhooks`).
    pub fn webhook_add(
        &self,
        url: String,
        events: [bool; 3],
    ) -> impl Future<Output = Result<WebhookSecret, String>> + use<> {
        let me = self.clone();
        async move {
            let body = json!({ "url": url, "events": names(events) });
            let j = me.call(Method::POST, me.hooks(""), Some(body)).await?;
            parse_secret(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `PUT .../webhooks/{hook}`: the address and events together.
    pub fn webhook_edit(
        &self,
        id: Uuid,
        url: String,
        events: [bool; 3],
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let body = json!({ "url": url, "events": names(events) });
        self.webhook_call(Method::PUT, format!("/{id}"), Some(body))
    }

    /// `PUT .../webhooks/{hook}`: on or off.
    pub fn webhook_enable(
        &self,
        id: Uuid,
        on: bool,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let body = json!({ "enabled": on });
        self.webhook_call(Method::PUT, format!("/{id}"), Some(body))
    }

    /// `POST .../webhooks/{hook}/test`.
    pub fn webhook_test(&self, id: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        self.webhook_call(Method::POST, format!("/{id}/test"), None)
    }

    /// `DELETE .../webhooks/{hook}`.
    pub fn webhook_remove(&self, id: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        self.webhook_call(Method::DELETE, format!("/{id}"), None)
    }

    /// `POST .../webhooks/{hook}/secret`.
    pub fn webhook_secret(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<WebhookSecret, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.hooks(&format!("/{id}/secret"));
            let j = me.call(Method::POST, path, None).await?;
            parse_secret(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// A request whose answer only says it worked.
    fn webhook_call(
        &self,
        method: Method,
        tail: String,
        body: Option<Value>,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.hooks(&tail);
            me.call(method, path, body).await.map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_list_and_keeps_secrets_out_of_debug_output() {
        let j = json!({
            "configured": true,
            "webhooks": [{
                "id": Uuid::from_u128(1), "url": "https://a.test/x",
                "events": ["project", "issue"], "enabled": true, "creator_is_admin": false,
                "waiting": 2, "failed": 1,
                "latest": {"outcome": "HTTP 500", "at": 7, "ok": false},
            }],
        });
        let list = parse_list(&j).unwrap();
        let h = &list.hooks[0];
        assert_eq!(h.events, [true, false, true]);
        assert_eq!((h.waiting, h.failed, h.creator_is_admin), (2, 1, false));
        assert_eq!(h.latest.as_ref().unwrap().outcome, "HTTP 500");
        assert_eq!(names(h.events), ["issue", "project"]);
        assert!(parse_list(&Value::Null).is_none());
        let s = parse_secret(&json!({"secret": "tlwh_topsecret"})).unwrap();
        assert!(!format!("{s:?}").contains("topsecret"));
    }
}
