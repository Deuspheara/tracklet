//! Where the caller is signed in: their sessions, and ending one.
//!
//! Owns: the `/api/web/devices` routes. Depends on: `signin` (ending a session).
use super::common::{Done, ErrorBody};
use super::session::WebAuth;
use crate::{error::*, signin, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct Device {
    pub id: Uuid,
    /// What an installed app calls its device; empty for a browser or the desktop app.
    pub name: String,
    /// When it signed in, in milliseconds.
    pub created_at: i64,
    /// When it was last heard of, to the minute.
    pub used_at: Option<i64>,
    /// The session of this request.
    pub current: bool,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_devices))
        .routes(routes!(revoke_device))
}

/// Your sessions that have not ended, the latest used first.
#[utoipa::path(get, path = "/devices", operation_id = "listDevices",
    responses((status = 200, body = Vec<Device>), (status = 401, body = ErrorBody)))]
async fn list_devices(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<Vec<Device>>> {
    let rows = sqlx::query!(
        r#"SELECT id, name,
               (extract(epoch FROM created_at) * 1000)::bigint AS "created_at!",
               (extract(epoch FROM last_used_at) * 1000)::bigint AS used_at
           FROM api_tokens
           WHERE account_id = $1 AND kind = 'session' AND (expires_at IS NULL OR expires_at > now())
           ORDER BY COALESCE(last_used_at, created_at) DESC"#,
        a.account_id
    )
    .fetch_all(&st.pg)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| Device {
                current: r.id == a.token_id,
                id: r.id,
                name: if r.name == crate::auth::BROWSER_SESSION {
                    String::new()
                } else {
                    r.name
                },
                created_at: r.created_at,
                used_at: r.used_at,
            })
            .collect(),
    ))
}

/// Sign one of your sessions out; what it holds open ends.
#[utoipa::path(delete, path = "/devices/{device}", operation_id = "revokeDevice",
    params(("device" = Uuid, Path)),
    responses((status = 200, body = Done), (status = 404, body = ErrorBody)))]
async fn revoke_device(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(device): Path<Uuid>,
) -> ApiResult<Json<Done>> {
    if !signin::end_session_of(&st, a.account_id, device).await? {
        return Err(ApiError::not_found("no such session"));
    }
    Ok(Json(Done { done: true }))
}
