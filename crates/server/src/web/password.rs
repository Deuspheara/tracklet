//! The optional password over the web API: signing in with it, and setting it (signed in).
//!
//! Owns: the `/api/web/password` and `/api/web/auth/password` routes. Depends on: `password` (the
//! rules), `second_factor`, `session`.
use super::common::{Done, ErrorBody};
use super::second_factor::{SecondFactorRequired, required};
use super::session::{FromApp, SessionInfo, WebAuth, native_device, opened};
use crate::auth::Proof;
use crate::throttle::ClientIp;
use crate::{error::*, i18n::Lang, password, second_factor, signin, state::AppState};
use axum::{
    Json,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Deserialize, ToSchema)]
pub struct PasswordSignIn {
    pub email: String,
    pub password: String,
    /// The name of an installed app's device, which is then answered with a token.
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct NewPassword {
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct PasswordStatus {
    pub set: bool,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(sign_in))
        .routes(routes!(status, set))
        .routes(routes!(remove))
}

#[utoipa::path(post, path = "/auth/password", operation_id = "signInWithPassword",
    request_body = PasswordSignIn,
    responses((status = 200, body = SessionInfo), (status = 400, body = ErrorBody), (status = 403, body = SecondFactorRequired), (status = 429, body = ErrorBody)))]
async fn sign_in(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Json(b): Json<PasswordSignIn>,
) -> ApiResult<Response> {
    let device = native_device(&headers, b.device.as_deref());
    let account = password::check(&st, &ip, &b.email, b.password).await?;
    signin::proven(&st, account).await?;
    if let Some(ticket) = second_factor::challenge(&st, account).await? {
        return Ok(required(ticket));
    }
    Ok(opened(&st, account, device, Proof::Password)
        .await?
        .into_response())
}

#[utoipa::path(get, path = "/password", operation_id = "passwordStatus",
    responses((status = 200, body = PasswordStatus), (status = 401, body = ErrorBody)))]
async fn status(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<PasswordStatus>> {
    a.unlimited()?;
    Ok(Json(PasswordStatus {
        set: password::is_set(&st, a.account_id).await?,
    }))
}

/// Set or replace it. Only shortly after signing in by mail or passkey.
#[utoipa::path(put, path = "/password", operation_id = "setPassword",
    request_body = NewPassword,
    responses((status = 200, body = Done), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn set(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
    Json(b): Json<NewPassword>,
) -> ApiResult<Json<Done>> {
    a.unlimited()?;
    let lang = Lang::from_headers(&headers);
    password::set(&st, a.account_id, a.token_id, b.password, lang).await?;
    Ok(Json(Done { done: true }))
}

#[utoipa::path(post, path = "/password/remove", operation_id = "removePassword",
    responses((status = 200, body = Done), (status = 403, body = ErrorBody)))]
async fn remove(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
) -> ApiResult<Json<Done>> {
    a.unlimited()?;
    password::remove(&st, a.account_id, a.token_id, Lang::from_headers(&headers)).await?;
    Ok(Json(Done { done: true }))
}
