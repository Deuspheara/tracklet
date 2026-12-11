//! The apps a person connected by OAuth (`crates/server/src/oauth/grants.rs`): the list of this
//! workspace's, and disconnecting one. Connecting happens in the browser (the web app's consent
//! screen), never here.
//!
//! Owns: `ConnectedApp` and the matching `ApiClient` methods.
//! Not allowed: rendering.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::Value;
use std::future::Future;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct ConnectedApp {
    /// The grant's id: what is disconnected.
    pub id: Uuid,
    pub name: String,
    /// Where its answers go; `None` for an app on a device.
    pub domain: Option<String>,
    /// It registered itself: nothing vouches for it.
    pub unverified: bool,
    /// An assistant, whose changes follow the agent rules (else an automation).
    pub assistant: bool,
    pub scopes: Vec<String>,
    /// Unix ms.
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    /// Changes in the last 30 days.
    pub changes: i64,
    pub webhooks: i64,
}

fn parse_app(v: &Value) -> Option<(Uuid, ConnectedApp)> {
    let workspace = v["workspace_id"].as_str()?.parse().ok()?;
    let app = ConnectedApp {
        id: v["id"].as_str()?.parse().ok()?,
        name: v["name"].as_str()?.into(),
        domain: v["domain"].as_str().map(str::to_string),
        unverified: v["registration"].as_str() == Some("dynamic"),
        assistant: v["kind"].as_str() != Some("automation"),
        scopes: v["scopes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        created_at: v["created_at"].as_i64().unwrap_or(0),
        last_used_at: v["last_used_at"].as_i64(),
        changes: v["changes"].as_i64().unwrap_or(0),
        webhooks: v["webhooks"].as_i64().unwrap_or(0),
    };
    Some((workspace, app))
}

/// The apps of `workspace` in an answer of `GET /me/connected-apps`.
pub fn parse_apps(v: &Value, workspace: Uuid) -> Option<Vec<ConnectedApp>> {
    Some(
        v["apps"]
            .as_array()?
            .iter()
            .filter_map(parse_app)
            .filter(|(ws, _)| *ws == workspace)
            .map(|(_, app)| app)
            .collect(),
    )
}

impl ApiClient {
    /// `GET /me/connected-apps`, this workspace's.
    pub fn connected_apps(
        &self,
    ) -> impl Future<Output = Result<Vec<ConnectedApp>, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me
                .call(Method::GET, "/me/connected-apps".into(), None)
                .await?;
            parse_apps(&j, me.workspace)
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `DELETE /me/connected-apps/{id}`: its access ends and its webhooks go.
    pub fn disconnect_app(&self, id: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            me.call(Method::DELETE, format!("/me/connected-apps/{id}"), None)
                .await
                .map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_this_workspaces_apps() {
        let ws = Uuid::from_u128(7);
        let j = json!({"apps": [
            {"id": Uuid::from_u128(1), "name": "Flows", "domain": "flows.example",
             "registration": "ours", "kind": "automation", "workspace_id": ws,
             "scopes": ["read", "write"], "created_at": 5, "last_used_at": null,
             "changes": 3, "webhooks": 1},
            {"id": Uuid::from_u128(2), "name": "Elsewhere", "registration": "dynamic",
             "kind": "assistant", "workspace_id": Uuid::from_u128(8), "scopes": []},
        ]});
        let apps = parse_apps(&j, ws).unwrap();
        assert_eq!(apps.len(), 1);
        let a = &apps[0];
        assert_eq!(
            (a.name.as_str(), a.domain.as_deref()),
            ("Flows", Some("flows.example"))
        );
        assert!(!a.assistant && !a.unverified);
        assert_eq!((a.changes, a.webhooks, a.last_used_at), (3, 1, None));
        assert!(parse_apps(&json!({}), ws).is_none());
    }
}
