//! A workspace's rules for agents: whether they run, what waits for a person, who reaches pull
//! requests, and the limits it set within the operator's maximums.
//!
//! Owns: `Settings`, `Change`, `load`, `save`. Tables: `ai_settings`.
//! Not allowed: deciding who may change them (`api`).
use super::access::PullAccess;
use super::limits::{Ceilings, Limit, Limits};
use crate::state::AppState;
use serde::Deserialize;
use serde_json::{Map, Value as J, json};
use std::collections::BTreeMap;
use tools::Policy;
use uuid::Uuid;

/// A workspace's rules for agents.
#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    /// Every write needs a person, however small.
    pub confirm_writes: bool,
    pub pull_requests: PullAccess,
    /// The limits the workspace set itself.
    pub own: Map<String, J>,
    /// The limits that hold: its own, or the defaults, within the operator's maximums.
    pub limits: Limits,
}

impl Settings {
    /// What the gate decides on.
    pub fn policy(&self) -> Policy {
        Policy {
            enabled: self.enabled,
            confirm_writes: self.confirm_writes,
            limits: self.limits.writes(),
        }
    }

    /// Every limit as a settings page shows it.
    pub fn listed(&self, ceilings: &Ceilings) -> Vec<J> {
        Limit::ALL
            .into_iter()
            .map(|limit| {
                let max = ceilings.get(limit);
                json!({
                    "key": limit.key(),
                    "value": self.limits.get(limit),
                    "own": self.own.get(limit.key()),
                    "default": limit.default_value().min(max),
                    "min": limit.least(),
                    "max": max,
                })
            })
            .collect()
    }
}

pub async fn load(st: &AppState, ws: Uuid) -> sqlx::Result<Settings> {
    let found = sqlx::query!(
        "SELECT enabled, confirm_writes, pull_request_access, limits FROM ai_settings
         WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(&st.pg)
    .await?;
    let ceilings = &st.cfg.ai_ceilings;
    Ok(match found {
        None => Settings {
            enabled: true,
            confirm_writes: false,
            pull_requests: PullAccess::default(),
            limits: Limits::of(&Map::new(), ceilings),
            own: Map::new(),
        },
        Some(s) => {
            let own = s.limits.as_object().cloned().unwrap_or_default();
            Settings {
                enabled: s.enabled,
                confirm_writes: s.confirm_writes,
                pull_requests: PullAccess::stored(&s.pull_request_access),
                limits: Limits::of(&own, ceilings),
                own,
            }
        }
    })
}

/// A change an admin asks for. What is left out stays.
#[derive(Debug, Deserialize)]
pub struct Change {
    pub enabled: bool,
    pub confirm_writes: bool,
    #[serde(default)]
    pub pull_request_access: Option<PullAccess>,
    /// By name; `null` goes back to the default.
    #[serde(default)]
    pub limits: BTreeMap<String, Option<i64>>,
}

impl Change {
    /// The limits to set and those to forget, or why the change cannot be.
    fn limits(&self, ceilings: &Ceilings) -> Result<(J, Vec<String>), String> {
        let (mut set, mut forget) = (Map::new(), vec![]);
        for (key, value) in &self.limits {
            let limit = Limit::of_key(key).ok_or_else(|| format!("there is no limit {key}"))?;
            let Some(value) = *value else {
                forget.push(key.clone());
                continue;
            };
            let (least, most) = (limit.least(), ceilings.get(limit));
            if !(least..=most).contains(&value) {
                return Err(format!(
                    "{key} can be from {least} to {most} on this server"
                ));
            }
            set.insert(key.clone(), json!(value));
        }
        Ok((J::Object(set), forget))
    }
}

/// Why a change was not saved.
#[derive(Debug)]
pub enum SaveError {
    Invalid(String),
    Database(sqlx::Error),
}

/// Keep `change`, made by `by`.
pub async fn save(st: &AppState, ws: Uuid, by: Uuid, change: &Change) -> Result<(), SaveError> {
    let (set, forget) = change
        .limits(&st.cfg.ai_ceilings)
        .map_err(SaveError::Invalid)?;
    let access = change.pull_request_access.map(PullAccess::as_str);
    sqlx::query!(
        "INSERT INTO ai_settings
             (workspace_id, enabled, confirm_writes, updated_by, pull_request_access, limits)
         VALUES ($1, $2, $3, $4, coalesce($5, $6), $7)
         ON CONFLICT (workspace_id) DO UPDATE
             SET enabled = $2, confirm_writes = $3, updated_by = $4, updated_at = now(),
                 pull_request_access = coalesce($5, ai_settings.pull_request_access),
                 limits = (ai_settings.limits || $7) - $8::text[]",
        ws,
        change.enabled,
        change.confirm_writes,
        by,
        access,
        PullAccess::default().as_str(),
        set,
        &forget
    )
    .execute(&st.pg)
    .await
    .map_err(SaveError::Database)?;
    tracing::info!(
        %ws, account = %by, enabled = change.enabled, pull_request_access = access,
        limits = %set, forgotten = ?forget, "agent rules changed"
    );
    Ok(())
}
