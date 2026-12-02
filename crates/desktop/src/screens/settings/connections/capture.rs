//! Capture-only seeding of the connections pages: the list, and the stand-in's and GitLab's
//! screens, which are drawn from their descriptions alone.
//!
//! Owns: `Tracklet::connections_capture`.
//! Entry points: `settings_capture` (`--route settings-connections [--state ...]`).
//! Depends on: `state`, `services::api_connectors`.
use super::super::*;
use crate::services::api_connectors::{
    ConnectorInfo, ConnectorStatus, ConnectorSummary, TeamChoice,
};
use crate::services::api_github_app::{Connection, Health};

fn standin() -> ConnectorInfo {
    ConnectorInfo {
        id: "standin".into(),
        name: "Stand-in".into(),
        summary: "A connector with no outside service, to try connections with.".into(),
        abilities: vec!["connect".into(), "sync".into()],
        resources: Some(("resource".into(), "resources".into())),
        per_team: true,
        settings: vec!["CONNECTOR_STAND_IN".into()],
        page: None,
    }
}

fn github() -> ConnectorInfo {
    ConnectorInfo {
        id: "github".into(),
        name: "GitHub".into(),
        summary: "Pull requests, branches and commits link to the issues they name and move them."
            .into(),
        abilities: vec![],
        resources: Some(("repository".into(), "repositories".into())),
        per_team: true,
        settings: vec!["GITHUB_APP_ID".into(), "GITHUB_APP_PRIVATE_KEY".into()],
        page: Some("github".into()),
    }
}

fn gitlab() -> ConnectorInfo {
    ConnectorInfo {
        id: "gitlab".into(),
        name: "GitLab".into(),
        summary:
            "Merge requests, branches and commits link to the issues they name and move them. \
                  Connecting uses your GitLab access to read merge requests and pushes and to add \
                  Tracklet's webhooks to your projects."
                .into(),
        abilities: vec!["connect".into(), "sync".into(), "webhook".into()],
        resources: Some(("project".into(), "projects".into())),
        per_team: true,
        settings: vec!["GITLAB_CLIENT_ID".into(), "GITLAB_CLIENT_SECRET".into()],
        page: None,
    }
}

impl Tracklet {
    /// `connections` (the list), `connections-standin`, `connections-standin-chosen`,
    /// `connections-github`, `connections-gitlab`.
    pub(crate) fn connections_capture(&mut self, state: Option<&str>) {
        let list = vec![
            ConnectorSummary {
                info: github(),
                configured: false,
                connections: 0,
                revoked: 0,
            },
            ConnectorSummary {
                info: standin(),
                configured: true,
                connections: 1,
                revoked: 0,
            },
        ];
        let mut list = list;
        if state == Some("connections-gitlab") {
            list.insert(
                1,
                ConnectorSummary {
                    info: gitlab(),
                    configured: true,
                    connections: 1,
                    revoked: 0,
                },
            );
        }
        let seq = self.settings.connections.list.begin();
        self.settings.connections.list.finish(seq, Ok(list));
        let info = match state {
            Some("connections-github") => github(),
            Some("connections-gitlab") => gitlab(),
            Some(s) if s.starts_with("connections-standin") => standin(),
            _ => return,
        };
        let now = display_now_ms();
        let teams: Vec<TeamChoice> = self
            .lookup
            .teams
            .iter()
            .enumerate()
            .map(|(n, t)| TeamChoice {
                id: t.id,
                name: t.name.clone(),
                resources: (n == 0 && state == Some("connections-standin-chosen"))
                    .then(|| vec!["alpha".to_string()]),
            })
            .collect();
        let standin = info.id != "github";
        let (account, resources): (&str, Vec<String>) = if info.id == "gitlab" {
            let projects = ["acme/platform/api", "acme/platform/web", "acme/docs"];
            ("ada", projects.map(String::from).to_vec())
        } else {
            (
                "Stand-in account",
                ["alpha", "beta", "gamma"].map(String::from).to_vec(),
            )
        };
        let status = ConnectorStatus {
            configured: standin,
            background: true,
            delayed_since: None,
            connections: standin
                .then(|| Connection {
                    id: Uuid::from_u128(901),
                    account: account.into(),
                    revoked: false,
                    health: Health::Unproven,
                    synced_at: Some(now - 60_000),
                    next_sync_at: Some(now + 3_600_000),
                    changed_at: None,
                    problem: None,
                    repositories: resources.clone(),
                })
                .into_iter()
                .collect(),
            choices: teams,
            resources: if standin { resources } else { vec![] },
            info,
        };
        self.settings.connections.open = Some(status.info.id.clone());
        self.settings
            .connections
            .listed
            .insert(Uuid::from_u128(901));
        let seq = self.settings.connections.status.begin();
        self.settings
            .connections
            .status
            .finish(seq, Ok(vec![status]));
    }
}
