//! Passkeys over the web API: making and managing them (signed in), signing in with one, and the restore keys
//! of the Android app.
//!
//! Owns: the `/api/web/passkeys`, `/api/web/restore-keys` and `/api/web/auth/{passkey,restore}` routes. Depends on: `passkeys` (the
//! rules), `session` (starting a session).
use super::common::{Done, ErrorBody};
use super::session::{FromApp, SessionInfo, WebAuth, WithCookie, native_device, opened};
use crate::auth::Proof;
use crate::throttle::{self, ClientIp};
use crate::{
    error::*,
    i18n::Lang,
    passkeys::{self, restore},
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as J;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct Passkey {
    pub id: Uuid,
    pub name: String,
    /// In milliseconds.
    pub created_at: i64,
    pub used_at: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct Passkeys {
    pub passkeys: Vec<Passkey>,
    /// Whether this session may add one now. When not, sign in again first.
    pub can_add: bool,
}

/// What to hand to the device: `options` is the WebAuthn JSON (`{"publicKey": …}`).
#[derive(Serialize, ToSchema)]
pub struct PasskeyQuestion {
    pub question: Uuid,
    #[schema(value_type = Object)]
    pub options: J,
}

#[derive(Deserialize, ToSchema)]
pub struct NewPasskey {
    pub question: Uuid,
    /// The device's answer, as WebAuthn's JSON.
    #[schema(value_type = Object)]
    pub credential: J,
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct NewRestoreKey {
    pub question: Uuid,
    /// The device's answer, as WebAuthn's JSON.
    #[schema(value_type = Object)]
    pub credential: J,
}

#[derive(Deserialize, ToSchema)]
pub struct PasskeyName {
    pub name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct PasskeyAnswer {
    pub question: Uuid,
    /// The device's answer, as WebAuthn's JSON.
    #[schema(value_type = Object)]
    pub credential: J,
    /// The name of an installed app's device, which is then answered with a token.
    #[serde(default)]
    pub device: Option<String>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_passkeys, add_passkey))
        .routes(routes!(passkey_options))
        .routes(routes!(rename_passkey, remove_passkey))
        .routes(routes!(sign_in_options))
        .routes(routes!(sign_in_with_passkey))
        .routes(routes!(restore_key_options))
        .routes(routes!(add_restore_key))
        .routes(routes!(restore_options))
        .routes(routes!(restore))
}

fn shown(k: passkeys::Passkey) -> Passkey {
    Passkey {
        id: k.id,
        name: k.name,
        created_at: k.created_at,
        used_at: k.used_at,
    }
}

fn question(q: passkeys::Question) -> Json<PasskeyQuestion> {
    Json(PasskeyQuestion {
        question: q.id,
        options: q.options,
    })
}

#[utoipa::path(get, path = "/passkeys", operation_id = "listPasskeys",
    responses((status = 200, body = Passkeys), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn list_passkeys(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<Passkeys>> {
    a.unlimited()?;
    let keys = passkeys::list(&st, a.account_id).await?;
    Ok(Json(Passkeys {
        passkeys: keys.into_iter().map(shown).collect(),
        can_add: passkeys::may_add(&st, a.token_id).await?,
    }))
}

/// Ask for a new passkey. Only shortly after signing in.
#[utoipa::path(post, path = "/passkeys/options", operation_id = "passkeyOptions",
    responses((status = 200, body = PasskeyQuestion), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn passkey_options(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<PasskeyQuestion>> {
    a.unlimited()?;
    Ok(question(
        passkeys::ask_new(&st, a.account_id, a.token_id).await?,
    ))
}

#[utoipa::path(post, path = "/passkeys", operation_id = "addPasskey", request_body = NewPasskey,
    responses((status = 200, body = Passkey), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn add_passkey(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
    Json(b): Json<NewPasskey>,
) -> ApiResult<Json<Passkey>> {
    a.unlimited()?;
    let lang = Lang::from_headers(&headers);
    let key = passkeys::register(
        &st,
        a.account_id,
        a.token_id,
        b.question,
        b.credential,
        &b.name,
        lang,
    )
    .await?;
    Ok(Json(shown(key)))
}

/// Rename a passkey. Only shortly after signing in.
#[utoipa::path(patch, path = "/passkeys/{passkey}", operation_id = "renamePasskey",
    params(("passkey" = Uuid, Path)), request_body = PasskeyName,
    responses((status = 200, body = Done), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody)))]
async fn rename_passkey(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(key): Path<Uuid>,
    Json(b): Json<PasskeyName>,
) -> ApiResult<Json<Done>> {
    a.unlimited()?;
    passkeys::rename(&st, a.account_id, a.token_id, key, &b.name).await?;
    Ok(Json(Done { done: true }))
}

/// Remove a passkey; the sessions it opened end. Only shortly after signing in.
#[utoipa::path(delete, path = "/passkeys/{passkey}", operation_id = "removePasskey",
    params(("passkey" = Uuid, Path)),
    responses((status = 200, body = Done), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn remove_passkey(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
    Path(key): Path<Uuid>,
) -> ApiResult<Json<Done>> {
    a.unlimited()?;
    let lang = Lang::from_headers(&headers);
    passkeys::remove(&st, a.account_id, a.token_id, key, lang).await?;
    Ok(Json(Done { done: true }))
}

/// Ask the app for a restore key. Only right after it signed in.
#[utoipa::path(post, path = "/restore-keys/options", operation_id = "restoreKeyOptions",
    responses((status = 200, body = PasskeyQuestion), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn restore_key_options(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<PasskeyQuestion>> {
    a.unlimited()?;
    Ok(question(
        restore::ask_new(&st, a.account_id, a.token_id).await?,
    ))
}

#[utoipa::path(post, path = "/restore-keys", operation_id = "addRestoreKey",
    request_body = NewRestoreKey,
    responses((status = 200, body = Done), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn add_restore_key(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Json(b): Json<NewRestoreKey>,
) -> ApiResult<Json<Done>> {
    a.unlimited()?;
    restore::register(&st, a.account_id, a.token_id, b.question, b.credential).await?;
    Ok(Json(Done { done: true }))
}

#[utoipa::path(post, path = "/auth/restore/options", operation_id = "restoreOptions",
    responses((status = 200, body = PasskeyQuestion), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn restore_options(
    State(st): State<AppState>,
    _: FromApp,
    ClientIp(ip): ClientIp,
) -> ApiResult<Json<PasskeyQuestion>> {
    limit(&st, "ask", &ip).await?;
    Ok(question(restore::ask_sign_in(&st).await?))
}

/// Redeem a restore key's answer: an installed app is signed in again, with a token.
#[utoipa::path(post, path = "/auth/restore/verify", operation_id = "restoreSignIn",
    request_body = PasskeyAnswer,
    responses((status = 200, body = SessionInfo), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 429, body = ErrorBody)))]
async fn restore(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Json(b): Json<PasskeyAnswer>,
) -> ApiResult<WithCookie<SessionInfo>> {
    limit(&st, "answer", &ip).await?;
    let device = native_device(&headers, b.device.as_deref())
        .ok_or_else(|| ApiError::bad("only the app restores a sign-in"))?;
    let (account, key, passkey) = restore::sign_in(&st, b.question, b.credential).await?;
    opened(&st, account, Some(device), Proof::Restore { key, passkey }).await
}

async fn limit(st: &AppState, step: &str, ip: &str) -> ApiResult<()> {
    let max = st.cfg.auth_limits.verify_per_ip;
    throttle::allow(st, &format!("passkey-{step}:ip:{ip}"), max).await
}

#[utoipa::path(post, path = "/auth/passkey/options", operation_id = "signInOptions",
    responses((status = 200, body = PasskeyQuestion), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn sign_in_options(
    State(st): State<AppState>,
    _: FromApp,
    ClientIp(ip): ClientIp,
) -> ApiResult<Json<PasskeyQuestion>> {
    limit(&st, "ask", &ip).await?;
    Ok(question(passkeys::ask_sign_in(&st).await?))
}

/// Redeem a passkey's answer and start a session.
#[utoipa::path(post, path = "/auth/passkey/verify", operation_id = "signInWithPasskey",
    request_body = PasskeyAnswer,
    responses((status = 200, body = SessionInfo), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn sign_in_with_passkey(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Json(b): Json<PasskeyAnswer>,
) -> ApiResult<WithCookie<SessionInfo>> {
    limit(&st, "answer", &ip).await?;
    let device = native_device(&headers, b.device.as_deref());
    let (account, key) = passkeys::sign_in(&st, b.question, b.credential).await?;
    opened(&st, account, device, Proof::Passkey(key)).await
}
