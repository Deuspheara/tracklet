//! A new team comes with its statuses and its first member, so it has its own route.
//!
//! Owns: `POST /api/web/workspaces/{ws}/teams`.
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::Json;
use model::*;
use serde::{Deserialize, Serialize};
use sync_server::default_team_ops;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct NewTeam {
    pub name: String,
    /// The prefix of its issue identifiers, such as `ENG`.
    pub key: String,
}

#[derive(Serialize, ToSchema)]
pub struct CreatedTeam {
    pub id: Uuid,
    pub key: String,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(create_team))
}

/// Create a team, with the usual statuses and you in it.
#[utoipa::path(post, path = "/workspaces/{ws}/teams", operation_id = "createTeam",
    params(("ws" = Uuid, Path)),
    request_body = NewTeam,
    responses((status = 200, body = CreatedTeam), (status = 400, body = ErrorBody), (status = 422, body = ErrorBody)))]
async fn create_team(mut ws: Workspace, Json(b): Json<NewTeam>) -> ApiResult<Json<CreatedTeam>> {
    let name = b.name.trim();
    let key = b.key.trim().to_uppercase();
    if name.is_empty() {
        return Err(ApiError::bad("a team needs a name"));
    }
    if !(2..=6).contains(&key.len()) || !key.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::bad("a team key is 2 to 6 letters or digits"));
    }
    if ws.rows(ModelKind::Team).any(|t| t.str("key") == key) {
        return Err(ApiError::bad("that key is already used"));
    }
    let id = Uuid::now_v7();
    let ops = default_team_ops(id, name, &key, ws.now_ms(), &[ws.user_id()]);
    ws.write(ops).await?;
    Ok(Json(CreatedTeam { id, key }))
}
