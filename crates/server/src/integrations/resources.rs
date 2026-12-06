//! Each team's choice of a connector's resources (for GitHub, repositories): a team without a
//! choice takes all of them, which is how it was before choices existed (ADR 0030).
//!
//! Owns: `PUT /workspaces/{id}/integrations/{provider}/teams/{team}/resources`, `choices`,
//! `known`, `teams_left_out`. Tables: `team_resources`.
//! Not allowed: deciding what a resource's items do to issues (the connector's applier).
use super::{Applier, connect::allow};
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::put,
};
use model::ModelKind;
use serde_json::{Value as J, json};
use std::collections::HashSet;
use sync_server::Store;
use uuid::Uuid;

/// Most resources one team may name.
const MAX_CHOSEN: usize = 500;
/// Longest name of one.
const MAX_NAME: usize = 200;

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/workspaces/{id}/integrations/{provider}/teams/{team}/resources",
        put(choose),
    )
}

/// Every team of the workspace with what it takes: `null` for all.
pub(crate) async fn choices(st: &AppState, ws: Uuid, provider: &str) -> ApiResult<Vec<J>> {
    let chosen = sqlx::query!(
        "SELECT team_id, resources FROM team_resources WHERE workspace_id = $1 AND provider = $2",
        ws,
        provider
    )
    .fetch_all(&st.pg)
    .await?;
    let ids = sqlx::query_scalar!(
        "SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'",
        ws
    )
    .fetch_all(&st.pg)
    .await?;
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

/// Every resource the workspace's connections of `provider` read, and every one a team chose.
pub(crate) async fn known(st: &AppState, ws: Uuid, provider: &str) -> ApiResult<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT r AS "r!" FROM (
               SELECT s.stream AS r FROM connection_streams s
               JOIN connections c ON c.id = s.connection_id
               WHERE c.workspace_id = $1 AND c.provider = $2
               UNION
               SELECT unnest(resources) FROM team_resources
               WHERE workspace_id = $1 AND provider = $2
           ) known ORDER BY 1"#,
        ws,
        provider
    )
    .fetch_all(&st.pg)
    .await?)
}

/// Names to show for resources whose id is not one (Slack's channels), by id.
pub(crate) async fn labels(
    st: &AppState,
    ws: Uuid,
    provider: &str,
) -> ApiResult<std::collections::BTreeMap<String, String>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (s.stream) s.stream, s.label FROM connection_streams s
         JOIN connections c ON c.id = s.connection_id
         WHERE c.workspace_id = $1 AND c.provider = $2 AND s.label IS NOT NULL
         ORDER BY s.stream",
    )
    .bind(ws)
    .bind(provider)
    .fetch_all(&st.pg)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The resources the workspace's live connections of `provider` read now.
async fn listed(st: &AppState, ws: Uuid, provider: &str) -> ApiResult<HashSet<String>> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT s.stream FROM connection_streams s
         JOIN connections c ON c.id = s.connection_id
         WHERE c.workspace_id = $1 AND c.provider = $2 AND c.revoked_at IS NULL",
    )
    .bind(ws)
    .bind(provider)
    .fetch_all(&st.pg)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The teams that chose resources of `provider` and left `resource` out.
pub(crate) async fn teams_left_out(
    pg: &sqlx::PgPool,
    ws: Uuid,
    provider: &str,
    resource: &str,
) -> sqlx::Result<HashSet<Uuid>> {
    let teams = sqlx::query_scalar!(
        "SELECT team_id FROM team_resources
         WHERE workspace_id = $1 AND provider = $2
           AND NOT EXISTS (SELECT 1 FROM unnest(resources) r WHERE lower(r) = lower($3))",
        ws,
        provider,
        resource
    )
    .fetch_all(pg)
    .await?;
    Ok(teams.into_iter().collect())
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

/// `PUT` with `resources`: a list of names, or `null` for all (the default).
async fn choose(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider, team)): Path<(Uuid, String, Uuid)>,
    Json(body): Json<J>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let entry = st.integrations.find(&provider)?;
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
    let names = read_names(body.get("resources").unwrap_or(&J::Null))?;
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
        let known = listed(&st, ws, &provider).await?;
        // Exactly as listed: Slack's ids are upper case, and `c123` would never post.
        if let Some(stray) = chosen.iter().find(|n| !known.contains(n.as_str())) {
            return Err(ApiError::bad(format!(
                "`{stray}` is not one this connection lists"
            )));
        }
    }
    match &names {
        None => {
            sqlx::query!(
                "DELETE FROM team_resources
                 WHERE workspace_id = $1 AND provider = $2 AND team_id = $3",
                ws,
                provider,
                team
            )
            .execute(&st.pg)
            .await?;
        }
        Some(names) => {
            sqlx::query!(
                "INSERT INTO team_resources (workspace_id, provider, team_id, resources, updated_by)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (workspace_id, provider, team_id)
                 DO UPDATE SET resources = $4, updated_by = $5, updated_at = now()",
                ws,
                provider,
                team,
                names,
                a.account_id
            )
            .execute(&st.pg)
            .await?;
        }
    }
    // What is open is read again, so that resources a team just took are applied to it.
    if entry.applier == Applier::CodeLinks {
        super::sync::read_again(&st, ws, &provider).await?;
    }
    // A team's Slack or Teams channels are where its news is posted, seen with this admin's
    // eyes.
    if provider == connectors::Provider::Slack.name()
        || provider == connectors::Provider::Teams.name()
    {
        let ids = names.clone().unwrap_or_default();
        super::slack::notify::routes_changed(&st, ws, &provider, team, &ids, a.account_id).await?;
    }
    tracing::info!(%ws, %provider, %team, account = %a.account_id, "team resources chosen");
    Ok(Json(json!({ "team": team, "resources": names })))
}
