//! A phone app's registration for push notifications, and what its person has pushed.
//!
//! The registration belongs to the session that made it: signing that session out, here or from
//! another device, ends the delivery.
//! The preferences also say what a person has sent to chat products (Slack, ADR 0032), and the
//! link to their chat account is made and removed here.
//!
//! Owns: `/api/web/push`, `/api/web/workspaces/{ws}/push-preferences`,
//! `/api/web/workspaces/{ws}/chat-link/{provider}`. Depends on: `push`, `integrations::slack`.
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
    /// What is sent to each chat product this workspace is connected to. Always answered;
    /// optional when written (left out, nothing of it changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<Vec<ChatPreference>>,
}

/// A person's own notifications in one chat product.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct ChatPreference {
    /// `slack`.
    pub provider: String,
    /// The product is connected to this workspace, so a person can link their account.
    #[serde(default)]
    pub available: bool,
    /// This person linked their account: messages go to them.
    #[serde(default)]
    pub linked: bool,
    /// Their name there, when linked.
    #[serde(default)]
    pub account: Option<String>,
    /// Which notifications are sent: bit `n` for the kind the inbox numbers `n`.
    pub kinds: i64,
}

#[derive(Serialize, ToSchema)]
pub struct ChatLink {
    /// Where to send the browser to sign in to the chat product.
    pub url: String,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(push_state, register_push, forget_push))
        .routes(routes!(push_preferences, set_push_preferences))
        .routes(routes!(start_chat_link, remove_chat_link))
}

/// What `user` has sent to chat products in `ws`.
async fn chat_preferences(ws: &Workspace) -> ApiResult<Vec<ChatPreference>> {
    use crate::integrations::slack::{link, notify};
    let st = ws.state();
    let connected =
        st.integrations.slack.is_some() && link::connection_of(st, ws.id()).await?.is_some();
    let account = link::linked(st, ws.id(), ws.user_id()).await?;
    Ok(vec![ChatPreference {
        provider: "slack".into(),
        available: connected,
        linked: connected && account.is_some(),
        account: account.filter(|_| connected),
        kinds: notify::kinds(st, ws.id(), ws.user_id()).await?,
    }])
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
    let chat = Some(chat_preferences(&ws).await?);
    Ok(Json(PushPreferences { kinds, chat }))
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
    // All or nothing: what cannot be kept is refused before anything is.
    if b.chat.iter().flatten().any(|c| c.provider != "slack") {
        return Err(ApiError::bad("unknown chat product"));
    }
    sqlx::query(
        "INSERT INTO push_prefs (workspace_id, user_id, kinds) VALUES ($1, $2, $3)
         ON CONFLICT (workspace_id, user_id) DO UPDATE SET kinds = EXCLUDED.kinds",
    )
    .bind(ws.id())
    .bind(ws.user_id())
    .bind(b.kinds)
    .execute(&ws.state().pg)
    .await?;
    for c in b.chat.iter().flatten() {
        match c.provider.as_str() {
            "slack" => {
                crate::integrations::slack::notify::set_kinds(
                    ws.state(),
                    ws.id(),
                    ws.user_id(),
                    c.kinds,
                )
                .await?
            }
            _ => return Err(ApiError::bad("unknown chat product")),
        }
    }
    let chat = Some(chat_preferences(&ws).await?);
    Ok(Json(PushPreferences {
        kinds: b.kinds,
        chat,
    }))
}

fn signed_in_only(ws: &Workspace) -> ApiResult<()> {
    if ws.auth.is_api_token() {
        return Err(ApiError::forbidden("sign in to link a chat account"));
    }
    Ok(())
}

/// Start linking your account of a chat product (`slack`): sign in there in the browser.
#[utoipa::path(post, path = "/workspaces/{ws}/chat-link/{provider}", operation_id = "startChatLink",
    params(("ws" = uuid::Uuid, Path), ("provider" = String, Path)),
    responses((status = 200, body = ChatLink), (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
async fn start_chat_link(
    ws: Workspace,
    axum::extract::Path((_, provider)): axum::extract::Path<(uuid::Uuid, String)>,
) -> ApiResult<Json<ChatLink>> {
    signed_in_only(&ws)?;
    if provider != "slack" {
        return Err(ApiError::not_found("unknown chat product"));
    }
    let url = crate::integrations::slack::link::start(ws.state(), ws.id(), ws.user_id()).await?;
    Ok(Json(ChatLink { url }))
}

/// Unlink your account of a chat product (`slack`): nothing is sent there any more.
#[utoipa::path(delete, path = "/workspaces/{ws}/chat-link/{provider}", operation_id = "removeChatLink",
    params(("ws" = uuid::Uuid, Path), ("provider" = String, Path)),
    responses((status = 200, body = Done), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn remove_chat_link(
    ws: Workspace,
    axum::extract::Path((_, provider)): axum::extract::Path<(uuid::Uuid, String)>,
) -> ApiResult<Json<Done>> {
    if provider != "slack" {
        return Err(ApiError::not_found("unknown chat product"));
    }
    crate::integrations::slack::link::unlink(ws.state(), ws.id(), ws.user_id()).await?;
    Ok(Json(Done { done: true }))
}
