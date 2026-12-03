//! Capture-only seeding of the connections pages: the list, and the stand-in's screen, which is
//! drawn from its description alone.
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

impl Tracklet {
    /// `connections` (the list), `connections-standin`, `connections-standin-chosen`,
    /// `connections-github`.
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
        let seq = self.settings.connections.list.begin();
        self.settings.connections.list.finish(seq, Ok(list));
        let info = match state {
            Some("connections-github") => github(),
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
        let standin = info.id == "standin";
        let status = ConnectorStatus {
            configured: standin,
            background: true,
            delayed_since: None,
            connections: standin
                .then(|| Connection {
                    id: Uuid::from_u128(901),
                    account: "Stand-in account".into(),
                    revoked: false,
                    health: Health::Unproven,
                    synced_at: Some(now - 60_000),
                    next_sync_at: Some(now + 3_600_000),
                    changed_at: None,
                    problem: None,
                    repositories: ["alpha", "beta", "gamma"].map(String::from).to_vec(),
                })
                .into_iter()
                .collect(),
            choices: teams,
            resources: if standin {
                ["alpha", "beta", "gamma"].map(String::from).to_vec()
            } else {
                vec![]
            },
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
