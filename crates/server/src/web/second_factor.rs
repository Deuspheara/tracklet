//! Two-step verification over the web API: finishing a sign-in, and managing it (signed in).
//!
//! Owns: the `/api/web/second-factor` and `/api/web/auth/second-factor` routes, and the answer
//! that asks for the second step. Depends on: `second_factor` (the rules), `session`.
use super::common::{Done, ErrorBody};
use super::session::{FromApp, SessionInfo, WebAuth, WithCookie, native_device, opened};
use crate::auth::Proof;
use crate::throttle::ClientIp;
use crate::{error::*, i18n::Lang, second_factor, state::AppState};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// The mail was right and a second step is asked. `error` is what an app that does not know this
/// answer shows.
#[derive(Serialize, ToSchema)]
pub struct SecondFactorRequired {
    pub error: String,
    /// To send back with the code, within five minutes.
    pub second_factor: String,
}

pub(crate) fn required(ticket: String) -> Response {
    let body = SecondFactorRequired {
        error: "this account uses two-step verification: update the app to sign in".into(),
        second_factor: ticket,
    };
    (StatusCode::FORBIDDEN, Json(body)).into_response()
}

#[derive(Deserialize, ToSchema)]
pub struct SecondFactorAnswer {
    pub second_factor: String,
    /// Six digits of the authenticator app, or a recovery code.
    pub code: String,
    /// The name of an installed app's device, which is then answered with a token.
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct SecondFactorCode {
    pub code: String,
}

#[derive(Serialize, ToSchema)]
pub struct SecondFactorStatus {
    /// Whether this server can offer it.
    pub available: bool,
    pub enabled: bool,
    pub recovery_codes_left: i64,
}

#[derive(Serialize, ToSchema)]
pub struct SecondFactorSetup {
    /// To type into the authenticator app.
    pub secret: String,
    /// The same as an `otpauth://` address, to show as a QR code.
    pub uri: String,
}

/// Shown once.
#[derive(Serialize, ToSchema)]
pub struct RecoveryCodes {
    pub codes: Vec<String>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(finish_sign_in))
        .routes(routes!(status))
        .routes(routes!(setup))
        .routes(routes!(confirm))
        .routes(routes!(recovery_codes))
        .routes(routes!(turn_off))
}

#[utoipa::path(post, path = "/auth/second-factor", operation_id = "finishSignIn",
    request_body = SecondFactorAnswer,
    responses((status = 200, body = SessionInfo), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn finish_sign_in(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Json(b): Json<SecondFactorAnswer>,
) -> ApiResult<WithCookie<SessionInfo>> {
    let device = native_device(&headers, b.device.as_deref());
    let account = second_factor::answer(&st, &ip, &b.second_factor, &b.code).await?;
    opened(&st, account, device, Proof::Mail).await
}

#[utoipa::path(get, path = "/second-factor", operation_id = "secondFactorStatus",
    responses((status = 200, body = SecondFactorStatus), (status = 401, body = ErrorBody)))]
async fn status(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<SecondFactorStatus>> {
    a.unlimited()?;
    let found = second_factor::status(&st, a.account_id).await?;
    Ok(Json(SecondFactorStatus {
        available: found.available,
        enabled: found.enabled,
        recovery_codes_left: found.recovery_codes_left,
    }))
}

/// Ask for a new secret. Only shortly after signing in.
#[utoipa::path(post, path = "/second-factor/setup", operation_id = "setUpSecondFactor",
    responses((status = 200, body = SecondFactorSetup), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn setup(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<SecondFactorSetup>> {
    a.unlimited()?;
    let made = second_factor::setup(&st, a.account_id, a.token_id).await?;
    Ok(Json(SecondFactorSetup {
        secret: made.secret,
        uri: made.uri,
    }))
}

#[utoipa::path(post, path = "/second-factor/confirm", operation_id = "confirmSecondFactor",
    request_body = SecondFactorCode,
    responses((status = 200, body = RecoveryCodes), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn confirm(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
    Json(b): Json<SecondFactorCode>,
) -> ApiResult<Json<RecoveryCodes>> {
    a.unlimited()?;
    let lang = Lang::from_headers(&headers);
    let codes = second_factor::confirm(&st, a.account_id, a.token_id, &b.code, lang).await?;
    Ok(Json(RecoveryCodes { codes }))
}

#[utoipa::path(post, path = "/second-factor/recovery-codes", operation_id = "newRecoveryCodes",
    request_body = SecondFactorCode,
    responses((status = 200, body = RecoveryCodes), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn recovery_codes(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Json(b): Json<SecondFactorCode>,
) -> ApiResult<Json<RecoveryCodes>> {
    a.unlimited()?;
    let codes = second_factor::new_codes(&st, a.account_id, &b.code).await?;
    Ok(Json(RecoveryCodes { codes }))
}

#[utoipa::path(post, path = "/second-factor/disable", operation_id = "disableSecondFactor",
    request_body = SecondFactorCode,
    responses((status = 200, body = Done), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn turn_off(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
    Json(b): Json<SecondFactorCode>,
) -> ApiResult<Json<Done>> {
    a.unlimited()?;
    second_factor::disable(&st, a.account_id, &b.code, Lang::from_headers(&headers)).await?;
    Ok(Json(Done { done: true }))
}
