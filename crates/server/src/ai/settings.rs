//! A workspace's rules for agents: whether they run, what waits for a person, who reaches pull
//! requests, and the limits it set within the operator's maximums.
//!
//! Owns: `Settings`, `Change`, `load`, `save`. Tables: `ai_settings`.
//! Not allowed: deciding who may change them (`api`).
use super::access::PullAccess;
use super::limits::{Ceilings, Limit, Limits};
use super::link;
use crate::state::AppState;
use serde::Deserialize;
use serde_json::{Map, Value as J, json};
use std::collections::{BTreeMap, BTreeSet};
use tools::Policy;
use uuid::Uuid;

/// A workspace's rules for agents.
#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    /// Every write needs a person, however small.
    pub confirm_writes: bool,
    pub pull_requests: PullAccess,
    /// Linking a pull request, and the comment that comes with it, asks nobody.
    pub link_without_approval: bool,
    /// Hosts its admins trust, besides this server and the forges it reads.
    pub allowed_domains: Vec<String>,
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
            unasked: self.link_without_approval.then_some(link::NAME),
            read_outside: false,
            odd_text: false,
            limits: self.limits.writes(),
        }
    }

    /// Where a link may lead: this server, the forges it reads, and the workspace's own list.
    pub fn known_hosts(&self, st: &AppState) -> Vec<String> {
        let gitlab = st.cfg.gitlab.as_ref().map(|g| g.instances());
        [st.cfg.public_url.as_str(), "https://github.com"]
            .into_iter()
            .chain(gitlab.unwrap_or_default())
            .filter_map(|url| url.split_once("://"))
            .filter_map(|(_, rest)| rest.split('/').next())
            .map(str::to_string)
            .chain(self.allowed_domains.iter().cloned())
            .collect()
    }

    /// Every limit as a settings page shows it.
    pub fn listed(&self, ceilings: &Ceilings) -> Vec<J> {
        Limit::ALL
            .into_iter()
            .map(|limit| {
                let max = ceilings.get(limit);
                let mut shown = json!({
                    "key": limit.key(),
                    "value": self.limits.get(limit),
                    "own": self.own.get(limit.key()),
                    "default": limit.default_value().min(max),
                    "min": limit.least(),
                    "max": max,
                });
                // A credit is a cent of model cost: the numbers of the money limit are credits.
                if limit == Limit::RunCost {
                    shown["unit"] = json!("credits");
                }
                shown
            })
            .collect()
    }
}

pub async fn load(st: &AppState, ws: Uuid) -> sqlx::Result<Settings> {
    let found = sqlx::query!(
        "SELECT enabled, confirm_writes, pull_request_access, link_without_approval, limits,
                allowed_domains
         FROM ai_settings WHERE workspace_id = $1",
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
            link_without_approval: false,
            allowed_domains: vec![],
            limits: Limits::of(&Map::new(), ceilings),
            own: Map::new(),
        },
        Some(s) => {
            let own = s.limits.as_object().cloned().unwrap_or_default();
            Settings {
                enabled: s.enabled,
                confirm_writes: s.confirm_writes,
                pull_requests: PullAccess::stored(&s.pull_request_access),
                link_without_approval: s.link_without_approval,
                allowed_domains: s.allowed_domains,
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
    #[serde(default)]
    pub link_without_approval: Option<bool>,
    /// The whole list; each a host, with its port if any. Subdomains are named one by one.
    #[serde(default)]
    pub allowed_domains: Option<Vec<String>>,
    /// By name; `null` goes back to the default.
    #[serde(default)]
    pub limits: BTreeMap<String, Option<i64>>,
}

impl Change {
    /// The list as it is kept, or why it cannot be.
    fn domains(&self) -> Result<Option<Vec<String>>, String> {
        let Some(named) = &self.allowed_domains else {
            return Ok(None);
        };
        let mut kept = BTreeSet::new();
        for name in named {
            let name = name.trim().to_ascii_lowercase();
            if !is_host(&name) {
                return Err(format!("{name} is not a domain, as in docs.example.com"));
            }
            kept.insert(name);
        }
        if kept.len() > MAX_DOMAINS {
            return Err(format!("no more than {MAX_DOMAINS} domains"));
        }
        Ok(Some(kept.into_iter().collect()))
    }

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

const MAX_DOMAINS: usize = 50;

/// A name of two parts or more, and a port: no scheme, path, user or wildcard.
fn is_host(name: &str) -> bool {
    let (host, port) = name
        .split_once(':')
        .map_or((name, None), |(h, p)| (h, Some(p)));
    let label =
        |l: &str| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    host.len() <= 253
        && host.split('.').count() > 1
        && host.split('.').all(label)
        && port.is_none_or(|p| p.parse::<u16>().is_ok())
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
    let domains = change.domains().map_err(SaveError::Invalid)?;
    let access = change.pull_request_access.map(PullAccess::as_str);
    sqlx::query!(
        "INSERT INTO ai_settings
             (workspace_id, enabled, confirm_writes, updated_by, pull_request_access, limits,
              link_without_approval, allowed_domains)
         VALUES ($1, $2, $3, $4, coalesce($5, $6), $7, coalesce($9, false),
                 coalesce($10, '{}'::text[]))
         ON CONFLICT (workspace_id) DO UPDATE
             SET enabled = $2, confirm_writes = $3, updated_by = $4, updated_at = now(),
                 pull_request_access = coalesce($5, ai_settings.pull_request_access),
                 limits = (ai_settings.limits || $7) - $8::text[],
                 link_without_approval = coalesce($9, ai_settings.link_without_approval),
                 allowed_domains = coalesce($10, ai_settings.allowed_domains)",
        ws,
        change.enabled,
        change.confirm_writes,
        by,
        access,
        PullAccess::default().as_str(),
        set,
        &forget,
        change.link_without_approval,
        domains.as_deref()
    )
    .execute(&st.pg)
    .await
    .map_err(SaveError::Database)?;
    tracing::info!(
        %ws, account = %by, enabled = change.enabled, pull_request_access = access,
        link_without_approval = change.link_without_approval,
        allowed_domains = ?domains, limits = %set, forgotten = ?forget, "agent rules changed"
    );
    Ok(())
}
