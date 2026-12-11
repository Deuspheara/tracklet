//! The GitHub App's endpoints (`crates/server/src/integrations/connect.rs`): the connections,
//! how each is doing, the team rules, sync now and disconnect.
//!
//! Owns: `GithubApp`, `Connection`, `Health` and the matching `ApiClient` methods.
//! Not allowed: rendering. Connecting happens in the browser, which GitHub sends back to.
use super::api_github::{GithubTeam, parse_team};
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::Value;
use std::future::Future;
use uuid::Uuid;

/// What the deliveries say about a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Healthy,
    /// Nothing heard lately, nothing known to be wrong.
    Unproven,
    /// A change was found that no delivery announced.
    Failing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub id: Uuid,
    pub account: String,
    /// GitHub withdrew the access: it must be connected again.
    pub revoked: bool,
    pub health: Health,
    pub synced_at: Option<i64>,
    pub next_sync_at: Option<i64>,
    pub changed_at: Option<i64>,
    pub problem: Option<String>,
    pub repositories: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct GithubApp {
    /// The server has a GitHub App's settings.
    pub configured: bool,
    /// The server runs background work, so connections sync.
    pub background: bool,
    /// Since when work has been waiting to start.
    pub delayed_since: Option<i64>,
    pub connections: Vec<Connection>,
    pub teams: Vec<GithubTeam>,
}

impl GithubApp {
    /// Whether there is anything to show of it.
    pub fn present(&self) -> bool {
        self.configured || !self.connections.is_empty()
    }
}

pub(crate) fn parse_connection(v: &Value) -> Option<Connection> {
    Some(Connection {
        id: v["id"].as_str()?.parse().ok()?,
        account: v["account"].as_str()?.into(),
        revoked: v["revoked"].as_bool()?,
        health: match v["health"].as_str()? {
            "healthy" => Health::Healthy,
            "failing" => Health::Failing,
            _ => Health::Unproven,
        },
        synced_at: v["synced_at"].as_i64(),
        next_sync_at: v["next_sync_at"].as_i64(),
        changed_at: v["changed_at"].as_i64(),
        problem: v["problem"].as_str().map(Into::into),
        repositories: v["repositories"]
            .as_array()?
            .iter()
            .filter_map(|r| r.as_str().map(Into::into))
            .collect(),
    })
}

fn parse_app(v: &Value) -> Option<GithubApp> {
    Some(GithubApp {
        configured: v["configured"].as_bool()?,
        background: v["background"].as_bool()?,
        delayed_since: v["delayed_since"].as_i64(),
        connections: v["connections"]
            .as_array()?
            .iter()
            .map(parse_connection)
            .collect::<Option<_>>()?,
        teams: v["teams"]
            .as_array()?
            .iter()
            .filter_map(parse_team)
            .collect(),
    })
}

impl ApiClient {
    fn github_app_path(&self, tail: &str) -> String {
        format!("/workspaces/{}/integrations/github{tail}", self.workspace)
    }

    /// `GET /workspaces/{id}/integrations/github`.
    pub fn github_app(&self) -> impl Future<Output = Result<GithubApp, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me.call(Method::GET, me.github_app_path(""), None).await?;
            parse_app(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `POST .../{connection}/sync`: read it again now.
    pub fn github_app_sync(
        &self,
        connection: Uuid,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.github_app_path(&format!("/{connection}/sync"));
            me.call(Method::POST, path, None).await.map(|_| ())
        }
    }

    /// `DELETE .../{connection}`.
    pub fn github_app_disconnect(
        &self,
        connection: Uuid,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.github_app_path(&format!("/{connection}"));
            me.call(Method::DELETE, path, None).await.map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_connections_and_hides_a_server_without_the_app() {
        let j = json!({
            "configured": true, "background": true, "delayed_since": null,
            "connections": [{
                "id": Uuid::from_u128(1), "account": "acme", "revoked": false,
                "health": "failing", "synced_at": 5, "next_sync_at": null, "changed_at": null,
                "problem": "x", "repositories": ["acme/app"],
            }],
            "teams": [],
        });
        let app = parse_app(&j).unwrap();
        assert_eq!(app.connections[0].health, Health::Failing);
        assert_eq!(app.connections[0].repositories, ["acme/app"]);
        assert!(app.present());
        assert!(!GithubApp::default().present());
        assert!(parse_app(&json!({})).is_none());
    }
}
