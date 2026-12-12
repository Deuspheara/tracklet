//! What each team takes of a connector's resources: read, and set.
//!
//! Owns: `choices`, `set`, what a list of names may hold.
//! Not allowed: checking the caller's rights (the route did).
use super::store;
use crate::error::{ApiError, ApiResult};
use crate::integrations::{Applier, Entry};
use crate::state::AppState;
use model::ModelKind;
use serde_json::{Value as J, json};
use std::collections::HashSet;
use sync_server::Store;
use uuid::Uuid;

/// Most resources one team may name.
const MAX_CHOSEN: usize = 500;
/// Longest name of one.
const MAX_NAME: usize = 200;

/// Every team of the workspace with what it takes: `null` for all.
pub(crate) async fn choices(st: &AppState, ws: Uuid, provider: &str) -> ApiResult<Vec<J>> {
    let chosen = store::chosen(&st.pg, ws, provider).await?;
    let ids = store::team_ids(&st.pg, ws).await?;
    let mut teams = vec![];
    for id in ids {
        let Some(team) = st.store.get(ws, ModelKind::Team, id).await? else {
            continue;
        };
        let resources = chosen
            .iter()
            .find(|c| c.team_id == id)
            .map(|c| &c.resources);
        teams.push(json!({
            "id": team.id,
            "name": team.str("name"),
            "key": team.str("key"),
            "resources": resources,
        }));
    }
    teams.sort_by_key(|t| t["name"].as_str().unwrap_or_default().to_lowercase());
    Ok(teams)
}

/// The names sent, cleaned: trimmed, each once whatever its case.
fn read_names(sent: &J) -> ApiResult<Option<Vec<String>>> {
    if sent.is_null() {
        return Ok(None);
    }
    let list = sent
        .as_array()
        .ok_or_else(|| ApiError::bad("`resources` is a list of names, or null for all"))?;
    if list.len() > MAX_CHOSEN {
        return Err(ApiError::bad(format!("at most {MAX_CHOSEN} resources")));
    }
    let mut seen = HashSet::new();
    let mut names = vec![];
    for item in list {
        let name = item
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty() && n.chars().count() <= MAX_NAME)
            .ok_or_else(|| ApiError::bad("each resource is a name of 1 to 200 characters"))?;
        if seen.insert(name.to_lowercase()) {
            names.push(name.to_string());
        }
    }
    Ok(Some(names))
}

/// Keep what `team` takes, as `by` sent it, and apply it: the names kept, or `None` for all.
pub(super) async fn set(
    st: &AppState,
    entry: &Entry,
    ws: Uuid,
    provider: &str,
    team: Uuid,
    sent: &J,
    by: Uuid,
) -> ApiResult<Option<Vec<String>>> {
    let per_team = entry
        .connector
        .description()
        .resources
        .is_some_and(|r| r.per_team);
    if !per_team {
        return Err(ApiError::bad(
            "teams do not choose among this connector's resources",
        ));
    }
    let names = read_names(sent)?;
    if st.store.get(ws, ModelKind::Team, team).await?.is_none() {
        return Err(ApiError::not_found("team not found"));
    }
    let default_all = entry
        .connector
        .description()
        .resources
        .is_some_and(|r| r.default_all);
    // Where a team takes none until it chooses (Slack's channels, Sentry's projects: ADR 0032),
    // only what the connection lists now may be chosen: a name typed in, or a channel renamed
    // or made in Slack, never redirects a team's news.
    if !default_all && let Some(chosen) = &names {
        let known = store::listed(&st.pg, ws, provider).await?;
        // Exactly as listed: Slack's ids are upper case, and `c123` would never post.
        if let Some(stray) = chosen.iter().find(|n| !known.contains(n.as_str())) {
            return Err(ApiError::bad(format!(
                "`{stray}` is not one this connection lists"
            )));
        }
    }
    match &names {
        None => {
            store::clear(&st.pg, ws, provider, team).await?;
        }
        Some(names) => {
            store::keep(&st.pg, ws, provider, team, names, by).await?;
        }
    }
    // What is open is read again, so that resources a team just took are applied to it.
    if entry.applier == Applier::CodeLinks {
        crate::integrations::sync::read_again(st, ws, provider).await?;
    }
    // A team's Slack or Teams channels are where its news is posted, seen with this admin's
    // eyes.
    if provider == connectors::Provider::Slack.name()
        || provider == connectors::Provider::Teams.name()
    {
        let ids = names.clone().unwrap_or_default();
        crate::integrations::slack::notify::routes_changed(st, ws, provider, team, &ids, by)
            .await?;
    }
    Ok(names)
}
