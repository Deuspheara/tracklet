//! The GitHub integration endpoints (`crates/server/src/github/admin.rs`): the connection and its
//! latest deliveries, per team rules, connect, new secret and disconnect.
//!
//! Owns: `GithubStatus`, `GithubTeam`, `GithubWebhook`, `RuleSlot` and the matching `ApiClient`
//! methods. A secret arrives only in the answer that created it and is never written to disk.
//! Not allowed: rendering.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use uuid::Uuid;

/// Which of a team's three automatic moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSlot {
    Start,
    Review,
    Merge,
}

impl RuleSlot {
    pub const ALL: [RuleSlot; 3] = [RuleSlot::Start, RuleSlot::Review, RuleSlot::Merge];

    /// Field of the server's rule.
    pub fn field(self) -> &'static str {
        match self {
            RuleSlot::Start => "on_start",
            RuleSlot::Review => "on_review",
            RuleSlot::Merge => "on_merge",
        }
    }
}

/// A status a team can be moved to (or not: canceled ones are never offered).
#[derive(Clone, Debug, PartialEq)]
pub struct StateChoice {
    pub id: Uuid,
    pub name: String,
    pub kind: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GithubTeam {
    pub id: Uuid,
    pub name: String,
    pub key: String,
    pub enabled: bool,
    /// Targets in `RuleSlot::ALL` order; `None` leaves the status alone.
    pub moves: [Option<Uuid>; 3],
    pub states: Vec<StateChoice>,
}

impl GithubTeam {
    pub fn target(&self, slot: RuleSlot) -> Option<&StateChoice> {
        let id = self.moves[slot as usize]?;
        self.states.iter().find(|s| s.id == id)
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct GithubStatus {
    /// The server has the key webhook secrets are made from.
    pub configured: bool,
    pub connected: bool,
    pub webhook_url: Option<String>,
    /// GitHub cannot reach that address.
    pub local_only: bool,
    /// When (unix ms) the latest accepted delivery arrived and what it did.
    pub last_delivery: Option<(i64, String)>,
    /// When a delivery was last refused for its signature.
    pub rejected_at: Option<i64>,
    pub teams: Vec<GithubTeam>,
}

/// A new webhook secret, shown once.
#[derive(Clone, PartialEq)]
pub struct GithubWebhook {
    pub url: String,
    pub secret: String,
}

impl std::fmt::Debug for GithubWebhook {
    /// Never prints the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GithubWebhook")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

fn id_of(v: &Value) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}

pub(super) fn parse_team(v: &Value) -> Option<GithubTeam> {
    let states = v["states"]
        .as_array()?
        .iter()
        .filter_map(|s| {
            Some(StateChoice {
                id: id_of(&s["id"])?,
                name: s["name"].as_str()?.into(),
                kind: s["kind"].as_i64()?,
            })
        })
        .collect();
    Some(GithubTeam {
        id: id_of(&v["id"])?,
        name: v["name"].as_str()?.into(),
        key: v["key"].as_str()?.into(),
        enabled: v["enabled"].as_bool()?,
        moves: RuleSlot::ALL.map(|slot| id_of(&v[slot.field()])),
        states,
    })
}

fn parse_status(v: &Value) -> Option<GithubStatus> {
    Some(GithubStatus {
        configured: v["configured"].as_bool()?,
        connected: v["connected"].as_bool()?,
        webhook_url: v["webhook_url"].as_str().map(Into::into),
        local_only: v["local_only"].as_bool().unwrap_or(false),
        last_delivery: v["last_delivery_at"]
            .as_i64()
            .zip(v["last_delivery"].as_str().map(Into::into)),
        rejected_at: v["rejected_at"].as_i64(),
        teams: v["teams"]
            .as_array()?
            .iter()
            .filter_map(parse_team)
            .collect(),
    })
}

fn parse_webhook(v: &Value) -> Option<GithubWebhook> {
    Some(GithubWebhook {
        url: v["webhook_url"].as_str()?.into(),
        secret: v["secret"].as_str()?.into(),
    })
}

impl ApiClient {
    fn github(&self, tail: &str) -> String {
        format!("/workspaces/{}/github{tail}", self.workspace)
    }

    /// `GET /workspaces/{id}/github`.
    pub fn github_status(&self) -> impl Future<Output = Result<GithubStatus, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me.call(Method::GET, me.github(""), None).await?;
            parse_status(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// Connect (`POST .../github`), or replace the secret of the connection (`.../secret`).
    pub fn github_webhook(
        &self,
        replace: bool,
    ) -> impl Future<Output = Result<GithubWebhook, String>> + use<> {
        let me = self.clone();
        async move {
            let tail = if replace { "/secret" } else { "" };
            let j = me.call(Method::POST, me.github(tail), None).await?;
            parse_webhook(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `DELETE .../github`.
    pub fn github_disconnect(&self) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            me.call(Method::DELETE, me.github(""), None)
                .await
                .map(|_| ())
        }
    }

    /// `PUT .../github/teams/{team}`: on or off, and optionally one move.
    pub fn github_set_team(
        &self,
        team: Uuid,
        enabled: bool,
        change: Option<(RuleSlot, Option<Uuid>)>,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let mut body = json!({ "enabled": enabled });
            if let Some((slot, state)) = change {
                body[slot.field()] = json!(state);
            }
            let path = me.github(&format!("/teams/{team}"));
            me.call(Method::PUT, path, Some(body)).await.map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_status_and_keeps_the_secret_out_of_debug_output() {
        let (team, state) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let j = json!({
            "configured": true, "connected": true, "webhook_url": "https://t.test/w",
            "local_only": false, "last_delivery_at": 5, "last_delivery": "ping",
            "rejected_at": null,
            "teams": [{
                "id": team, "name": "Eng", "key": "ENG", "enabled": true,
                "on_start": state, "on_review": null, "on_merge": Uuid::from_u128(9),
                "states": [{"id": state, "name": "In Progress", "kind": 2}],
            }],
        });
        let s = parse_status(&j).unwrap();
        assert_eq!(s.last_delivery, Some((5, "ping".into())));
        let t = &s.teams[0];
        assert_eq!(t.target(RuleSlot::Start).unwrap().name, "In Progress");
        assert!(t.target(RuleSlot::Review).is_none());
        // A status that no longer exists reads as "do not move".
        assert!(t.target(RuleSlot::Merge).is_none());
        assert!(parse_status(&Value::Null).is_none());
        let w = parse_webhook(&json!({"webhook_url": "u", "secret": "ghwh_topsecret"})).unwrap();
        assert!(!format!("{w:?}").contains("topsecret"));
    }
}
