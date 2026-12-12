//! Each team's choice of a connector's resources (for GitHub, repositories): a team without a
//! choice takes all of them, which is how it was before choices existed (ADR 0030).
//!
//! Owns: `PUT /workspaces/{id}/integrations/{provider}/teams/{team}/resources`, `known`,
//! `labels`, `teams_left_out`. Parts: `choice` (what a team takes), `store` (the queries).
//! Not allowed: deciding what a resource's items do to issues (the connector's applier).
mod choice;
mod store;

pub(crate) use choice::choices;

use super::connect::allow;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::put,
};
use serde_json::{Value as J, json};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/workspaces/{id}/integrations/{provider}/teams/{team}/resources",
        put(choose),
    )
}

/// Every resource the workspace's connections of `provider` read, and every one a team chose.
pub(crate) async fn known(st: &AppState, ws: Uuid, provider: &str) -> ApiResult<Vec<String>> {
    Ok(store::known(&st.pg, ws, provider).await?)
}

/// Names to show for resources whose id is not one (Slack's channels), by id.
pub(crate) async fn labels(
    st: &AppState,
    ws: Uuid,
    provider: &str,
) -> ApiResult<BTreeMap<String, String>> {
    Ok(store::labels(&st.pg, ws, provider).await?)
}

/// The teams that chose resources of `provider` and left `resource` out.
pub(crate) async fn teams_left_out(
    pg: &sqlx::PgPool,
    ws: Uuid,
    provider: &str,
    resource: &str,
) -> sqlx::Result<HashSet<Uuid>> {
    store::teams_left_out(pg, ws, provider, resource).await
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
    let sent = body.get("resources").unwrap_or(&J::Null);
    let by = a.account_id;
    let names = choice::set(&st, entry, ws, &provider, team, sent, by).await?;
    tracing::info!(%ws, %provider, %team, account = %by, "team resources chosen");
    Ok(Json(json!({ "team": team, "resources": names })))
}
