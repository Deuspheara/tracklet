//! Each team's rule: which statuses a branch, a review and a merge move its issues to.
//!
//! Owns: reading the teams with their rules and changing one. Not allowed: routes, or deciding
//! who may change them (the handler asks first).
use super::{plan::Rule, store};
use crate::{error::*, state::*};
use model::*;
use serde_json::{Value as J, json};
use sync_server::Store;
use uuid::Uuid;

/// The statuses of `team`, in the order its board shows them.
async fn states_of(st: &AppState, ws: Uuid, team: Uuid) -> ApiResult<Vec<Row>> {
    let mut states = st
        .store
        .by_index(ws, ModelKind::WorkflowState, "team_id", team)
        .await?;
    states.sort_by_key(|s| (s.int("kind"), s.str("position").to_string()));
    Ok(states)
}

/// Every team of the workspace with its statuses.
async fn teams(st: &AppState, ws: Uuid) -> ApiResult<Vec<(Row, Vec<Row>)>> {
    let mut out = vec![];
    for id in store::team_ids(&st.pg, ws).await? {
        let Some(team) = st.store.get(ws, ModelKind::Team, id).await? else {
            continue;
        };
        out.push((team, states_of(st, ws, id).await?));
    }
    out.sort_by_key(|(t, _)| t.str("name").to_lowercase());
    Ok(out)
}

/// Every team with its statuses and its rule.
pub(super) async fn teams_with_rules(st: &AppState, ws: Uuid) -> ApiResult<Vec<J>> {
    let rules = store::team_rules(&st.pg, ws).await?;
    Ok(teams(st, ws)
        .await?
        .iter()
        .map(|(team, states)| {
            let rule = rules.iter().find(|r| r.team_id == team.id);
            json!({
                "id": team.id,
                "name": team.str("name"),
                "key": team.str("key"),
                "enabled": rule.is_some_and(|r| r.enabled),
                "on_start": rule.and_then(|r| r.on_start),
                "on_review": rule.and_then(|r| r.on_review),
                "on_merge": rule.and_then(|r| r.on_merge),
                "states": states.iter().map(|s| json!({
                    "id": s.id, "name": s.str("name"), "kind": s.int("kind"),
                })).collect::<Vec<_>>(),
            })
        })
        .collect())
}

/// The connectors whose links move issues by these rules: GitHub's and GitLab's (ADR 0031).
fn code_link_providers(st: &AppState) -> Vec<String> {
    st.integrations
        .connectors
        .iter()
        .filter(|(_, e)| e.applier == crate::integrations::Applier::CodeLinks)
        .map(|(id, _)| id.clone())
        .collect()
}

/// Whether the workspace has anything these rules serve: the webhook, or a code connection.
async fn reachable(st: &AppState, ws: Uuid) -> ApiResult<bool> {
    Ok(store::has_source(&st.pg, ws, &code_link_providers(st)).await?)
}

/// The rule a team starts with: In Progress, a review status when it has one, and Done.
fn default_rule(states: &[Row]) -> Rule {
    let first = |kind| states.iter().find(|s| s.int("kind") == kind).map(|s| s.id);
    let started = first(STATE_STARTED);
    let review = states
        .iter()
        .find(|s| s.int("kind") == STATE_STARTED && s.str("name").to_lowercase().contains("review"))
        .map(|s| s.id);
    Rule {
        on_start: started,
        on_review: review.or(started),
        on_merge: first(STATE_DONE),
    }
}

/// `base` with the statuses `body` names: a field left out keeps its value, `null` moves nothing.
fn picked(body: &J, base: Rule, states: &[Row]) -> ApiResult<Rule> {
    let pick = |name: &str, kept: Option<Uuid>| -> ApiResult<Option<Uuid>> {
        let Some(sent) = body.get(name) else {
            return Ok(kept);
        };
        if sent.is_null() {
            return Ok(None);
        }
        let id = sent.as_str().and_then(|s| s.parse::<Uuid>().ok());
        let state = states.iter().find(|s| Some(s.id) == id);
        match state {
            Some(s) if s.int("kind") != STATE_CANCELED => Ok(Some(s.id)),
            _ => Err(ApiError::bad(format!(
                "`{name}` is not a status this team can be moved to"
            ))),
        }
    };
    Ok(Rule {
        on_start: pick("on_start", base.on_start)?,
        on_review: pick("on_review", base.on_review)?,
        on_merge: pick("on_merge", base.on_merge)?,
    })
}

/// Turn the rule of `team` on or off with the statuses `body` names: the rule as saved. A team set
/// up for the first time gets the defaults.
pub(super) async fn change(
    st: &AppState,
    ws: Uuid,
    team: Uuid,
    enabled: bool,
    body: &J,
) -> ApiResult<Rule> {
    if st.store.get(ws, ModelKind::Team, team).await?.is_none() {
        return Err(ApiError::not_found("team not found"));
    }
    let states = states_of(st, ws, team).await?;
    if !reachable(st, ws).await? {
        return Err(super::not_connected());
    }
    let old = store::team_rule(&st.pg, ws, team).await?;
    let newly = enabled && !old.as_ref().is_some_and(|r| r.enabled);
    let base = old.map_or_else(
        || default_rule(&states),
        |r| Rule {
            on_start: r.on_start,
            on_review: r.on_review,
            on_merge: r.on_merge,
        },
    );
    let rule = picked(body, base, &states)?;
    store::save_rule(&st.pg, ws, team, enabled, &rule).await?;
    if newly {
        // Code connections look again at what is open: the team's issues were passed by.
        for provider in code_link_providers(st) {
            crate::integrations::sync::read_again(st, ws, &provider).await?;
        }
    }
    Ok(rule)
}
