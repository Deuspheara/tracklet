//! A phone app's registration for push notifications, and what its person has pushed.
//!
//! The registration belongs to the session that made it: signing that session out, here or from
//! another device, ends the delivery.
//! Owns: `/api/web/push` and `/api/web/workspaces/{ws}/push-preferences`. Depends on: `push`.
use super::common::{Done, ErrorBody};
use super::session::WebAuth;
use super::workspace::Workspace;
use crate::{error::*, push, state::AppState};
use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// The longest device token taken; both services' are far shorter.
const TOKEN_MAX: usize = 512;

#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PushPlatform {
    Ios,
    Android,
}

impl From<PushPlatform> for push::Platform {
    fn from(platform: PushPlatform) -> Self {
        match platform {
            PushPlatform::Ios => push::Platform::Ios,
            PushPlatform::Android => push::Platform::Android,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct PushState {
    /// The platforms this server can push to: asking a person for permission is of no use on
    /// another.
    pub available: Vec<PushPlatform>,
    /// This session's app is registered.
    pub registered: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct PushRegistration {
    pub platform: PushPlatform,
    /// What the phone's push service calls this installed app.
    pub token: String,
    /// An iOS development build, reached through Apple's sandbox.
    #[serde(default)]
    pub sandbox: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PushPreferences {
    /// Which notifications are pushed: bit `n` for the kind the inbox numbers `n`.
    pub kinds: i64,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(push_state, register_push, forget_push))
        .routes(routes!(push_preferences, set_push_preferences))
}

fn available(st: &AppState) -> Vec<PushPlatform> {
    [
        (PushPlatform::Ios, st.cfg.apns.is_some()),
        (PushPlatform::Android, st.cfg.fcm.is_some()),
    ]
    .into_iter()
    .filter_map(|(platform, configured)| configured.then_some(platform))
    .collect()
}

/// Whether this server pushes, and whether this app is registered with it.
#[utoipa::path(get, path = "/push", operation_id = "getPush",
    responses((status = 200, body = PushState), (status = 401, body = ErrorBody)))]
async fn push_state(State(st): State<AppState>, WebAuth(a): WebAuth) -> ApiResult<Json<PushState>> {
    let registered: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM push_devices WHERE session_id = $1)")
            .bind(a.token_id)
            .fetch_one(&st.pg)
            .await?;
    Ok(Json(PushState {
        available: available(&st),
        registered,
    }))
}

/// Push this session's notifications to the app that asks. Sent again, it replaces the token.
#[utoipa::path(put, path = "/push", operation_id = "registerPush",
    request_body = PushRegistration,
    responses((status = 200, body = Done), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
async fn register_push(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Json(b): Json<PushRegistration>,
) -> ApiResult<Json<Done>> {
    if a.is_api_token() {
        return Err(ApiError::forbidden(
            "only a signed-in app registers for push",
        ));
    }
    let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-');
    if b.token.is_empty() || b.token.len() > TOKEN_MAX || !b.token.chars().all(fits) {
        return Err(ApiError::bad("not a device token"));
    }
    let platform = push::Platform::from(b.platform).word();
    let mut tx = st.pg.begin().await?;
    // A phone that signed in again, as someone else perhaps, is no longer the old session's.
    sqlx::query("DELETE FROM push_devices WHERE platform = $1 AND token = $2 AND session_id <> $3")
        .bind(platform)
        .bind(&b.token)
        .bind(a.token_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO push_devices (session_id, account_id, platform, token, sandbox)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (session_id) DO UPDATE
         SET platform = EXCLUDED.platform, token = EXCLUDED.token, sandbox = EXCLUDED.sandbox",
    )
    .bind(a.token_id)
    .bind(a.account_id)
    .bind(platform)
    .bind(&b.token)
    .bind(b.sandbox)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Done { done: true }))
}

/// Stop pushing to this session's app.
#[utoipa::path(delete, path = "/push", operation_id = "forgetPush",
    responses((status = 200, body = Done), (status = 401, body = ErrorBody)))]
async fn forget_push(State(st): State<AppState>, WebAuth(a): WebAuth) -> ApiResult<Json<Done>> {
    sqlx::query("DELETE FROM push_devices WHERE session_id = $1")
        .bind(a.token_id)
        .execute(&st.pg)
        .await?;
    Ok(Json(Done { done: true }))
}

/// Which of your notifications in this workspace are pushed.
#[utoipa::path(get, path = "/workspaces/{ws}/push-preferences", operation_id = "getPushPreferences",
    params(("ws" = uuid::Uuid, Path)),
    responses((status = 200, body = PushPreferences), (status = 401, body = ErrorBody)))]
async fn push_preferences(ws: Workspace) -> ApiResult<Json<PushPreferences>> {
    let kinds = push::kinds(ws.state(), ws.id(), ws.user_id()).await?;
    Ok(Json(PushPreferences { kinds }))
}

/// Choose which of your notifications in this workspace are pushed.
#[utoipa::path(put, path = "/workspaces/{ws}/push-preferences", operation_id = "setPushPreferences",
    params(("ws" = uuid::Uuid, Path)),
    request_body = PushPreferences,
    responses((status = 200, body = PushPreferences), (status = 401, body = ErrorBody)))]
async fn set_push_preferences(
    ws: Workspace,
    Json(b): Json<PushPreferences>,
) -> ApiResult<Json<PushPreferences>> {
    sqlx::query(
        "INSERT INTO push_prefs (workspace_id, user_id, kinds) VALUES ($1, $2, $3)
         ON CONFLICT (workspace_id, user_id) DO UPDATE SET kinds = EXCLUDED.kinds",
    )
    .bind(ws.id())
    .bind(ws.user_id())
    .bind(b.kinds)
    .execute(&ws.state().pg)
    .await?;
    Ok(Json(b))
}
