//! The connector registry's endpoints (`crates/server/src/integrations`, ADR 0030): every
//! connector the server knows, one connector's connections and each team's choice of its
//! resources. Screens are drawn from the descriptions, so a new connector needs no code here.
//!
//! Owns: `ConnectorInfo`, `ConnectorSummary`, `ConnectorStatus`, `TeamChoice` and the matching
//! `ApiClient` methods.
//! Not allowed: rendering. Connecting happens in the browser, which the provider sends back to.
use super::api_github_app::{Connection, parse_connection};
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use uuid::Uuid;

/// What a connector is, as the server describes it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConnectorInfo {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// What it can do on this server: `connect`, `sync`, `webhook`, `write`.
    pub abilities: Vec<String>,
    /// How it names what it reads, one and several; `None` when it reads nothing.
    pub resources: Option<(String, String)>,
    /// Teams may choose among its resources.
    pub per_team: bool,
    /// A team that chose nothing takes all of them; otherwise none (Slack, Sentry: ADR 0032).
    pub default_all: bool,
    /// The server's settings that turn it on.
    pub settings: Vec<String>,
    /// A settings page of its own (`github`).
    pub page: Option<String>,
}

impl ConnectorInfo {
    pub fn can(&self, ability: &str) -> bool {
        self.abilities.iter().any(|a| a == ability)
    }

    /// How it names what it reads: (one, several).
    pub fn words(&self) -> (String, String) {
        self.resources
            .clone()
            .unwrap_or_else(|| ("resource".into(), "resources".into()))
    }
}

/// One line of the connections list.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConnectorSummary {
    pub info: ConnectorInfo,
    pub configured: bool,
    pub connections: i64,
    pub revoked: i64,
}

/// A team and the resources it takes: `None` for all of them.
#[derive(Clone, Debug, PartialEq)]
pub struct TeamChoice {
    pub id: Uuid,
    pub name: String,
    pub resources: Option<Vec<String>>,
}

/// One connector's connections in the workspace.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConnectorStatus {
    pub info: ConnectorInfo,
    pub configured: bool,
    pub background: bool,
    pub delayed_since: Option<i64>,
    pub connections: Vec<Connection>,
    pub choices: Vec<TeamChoice>,
    /// Every resource read or chosen.
    pub resources: Vec<String>,
    /// Names to show for resources whose id is not one (Slack's channels), by id.
    pub labels: std::collections::BTreeMap<String, String>,
}

impl ConnectorStatus {
    /// How a resource is shown: a channel by its name, anything else as it is.
    pub fn shown(&self, resource: &str) -> String {
        match self.labels.get(resource) {
            Some(name) => format!("#{name}"),
            None => resource.to_string(),
        }
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(Into::into))
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn parse_info(v: &Value) -> Option<ConnectorInfo> {
    let resources = &v["resources"];
    Some(ConnectorInfo {
        id: v["id"].as_str()?.into(),
        name: v["name"].as_str()?.into(),
        summary: v["summary"].as_str().unwrap_or_default().into(),
        abilities: strings(&v["abilities"]),
        resources: resources["one"]
            .as_str()
            .zip(resources["many"].as_str())
            .map(|(one, many)| (one.into(), many.into())),
        per_team: resources["per_team"].as_bool().unwrap_or(false),
        // Servers before ADR 0032 only had connectors that take all by default.
        default_all: resources["default_all"].as_bool().unwrap_or(true),
        settings: strings(&v["settings"]),
        page: v["page"].as_str().map(Into::into),
    })
}

fn parse_list(v: &Value) -> Option<Vec<ConnectorSummary>> {
    v["connectors"]
        .as_array()?
        .iter()
        .map(|c| {
            Some(ConnectorSummary {
                info: parse_info(&c["connector"])?,
                configured: c["configured"].as_bool()?,
                connections: c["connections"].as_i64().unwrap_or(0),
                revoked: c["revoked"].as_i64().unwrap_or(0),
            })
        })
        .collect()
}

fn parse_status(v: &Value) -> Option<ConnectorStatus> {
    Some(ConnectorStatus {
        info: parse_info(&v["connector"])?,
        configured: v["configured"].as_bool()?,
        background: v["background"].as_bool()?,
        delayed_since: v["delayed_since"].as_i64(),
        connections: v["connections"]
            .as_array()?
            .iter()
            .map(parse_connection)
            .collect::<Option<_>>()?,
        choices: v["choices"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| {
                        Some(TeamChoice {
                            id: t["id"].as_str()?.parse().ok()?,
                            name: t["name"].as_str()?.into(),
                            resources: t["resources"].as_array().map(|_| strings(&t["resources"])),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        resources: strings(&v["resources"]),
        labels: v["labels"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

impl ApiClient {
    fn connector_path(&self, provider: &str, tail: &str) -> String {
        // Connector ids are plain words; anything else is dropped rather than sent.
        let provider: String = provider
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .collect();
        format!(
            "/workspaces/{}/integrations/{provider}{tail}",
            self.workspace
        )
    }

    /// `GET /workspaces/{id}/connectors`.
    pub fn connectors(
        &self,
    ) -> impl Future<Output = Result<Vec<ConnectorSummary>, String>> + use<> {
        let me = self.clone();
        async move {
            let path = format!("/workspaces/{}/connectors", me.workspace);
            let j = me.call(Method::GET, path, None).await?;
            parse_list(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `GET /workspaces/{id}/integrations/{provider}`.
    pub fn connector_status(
        &self,
        provider: &str,
    ) -> impl Future<Output = Result<ConnectorStatus, String>> + use<> {
        let me = self.clone();
        let path = self.connector_path(provider, "");
        async move {
            let j = me.call(Method::GET, path, None).await?;
            parse_status(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `POST .../{connection}/sync`.
    pub fn connector_sync(
        &self,
        provider: &str,
        connection: Uuid,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        let path = self.connector_path(provider, &format!("/{connection}/sync"));
        async move { me.call(Method::POST, path, None).await.map(|_| ()) }
    }

    /// `DELETE .../{connection}`.
    pub fn connector_disconnect(
        &self,
        provider: &str,
        connection: Uuid,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        let path = self.connector_path(provider, &format!("/{connection}"));
        async move { me.call(Method::DELETE, path, None).await.map(|_| ()) }
    }

    /// `PUT .../teams/{team}/resources`: `None` for all of them.
    pub fn connector_choose(
        &self,
        provider: &str,
        team: Uuid,
        resources: Option<Vec<String>>,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        let path = self.connector_path(provider, &format!("/teams/{team}/resources"));
        async move {
            let body = json!({ "resources": resources });
            me.call(Method::PUT, path, Some(body)).await.map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_any_connector_from_its_description() {
        let standin = json!({
            "id": "standin", "name": "Stand-in", "summary": "s", "sign_in": "none",
            "abilities": ["connect", "sync"], "events": [],
            "resources": {"one": "resource", "many": "resources", "url": null, "per_team": true},
            "settings": ["CONNECTOR_STAND_IN"], "link_hosts": [], "page": null,
            "webhook_path": null,
        });
        let list = json!({"background": true, "connectors": [
            {"connector": standin, "configured": true, "connections": 2, "revoked": 1},
        ]});
        let list = parse_list(&list).unwrap();
        assert_eq!(list[0].info.name, "Stand-in");
        assert!(list[0].info.can("sync") && !list[0].info.can("write"));
        assert_eq!((list[0].connections, list[0].revoked), (2, 1));
        let team = Uuid::from_u128(7);
        let status = json!({
            "configured": true, "background": false, "delayed_since": null,
            "connections": [], "teams": [], "connector": standin,
            "choices": [
                {"id": team, "name": "Eng", "key": "ENG", "resources": null},
                {"id": Uuid::from_u128(8), "name": "Ops", "key": "OPS", "resources": ["alpha"]},
            ],
            "resources": ["alpha", "beta"],
        });
        let status = parse_status(&status).unwrap();
        assert_eq!(status.choices[0].resources, None);
        assert_eq!(status.choices[1].resources, Some(vec!["alpha".to_string()]));
        assert_eq!(status.info.words().1, "resources");
        assert!(parse_status(&json!({"configured": true})).is_none());
        assert!(status.info.default_all);
        let mut slack = status_json_with_labels();
        slack["connector"]["resources"]["default_all"] = json!(false);
        let slack = parse_status(&slack).unwrap();
        assert!(!slack.info.default_all);
        assert_eq!(slack.shown("C1"), "#eng");
        assert_eq!(slack.shown("C2"), "C2");
    }

    fn status_json_with_labels() -> Value {
        json!({
            "configured": true, "background": false, "delayed_since": null,
            "connections": [], "teams": [],
            "connector": {"id": "slack", "name": "Slack", "abilities": [],
                          "resources": {"one": "channel", "many": "channels", "per_team": true}},
            "choices": [], "resources": ["C1", "C2"], "labels": {"C1": "eng"},
        })
    }
}
