//! A signed-in browser page asks for the code that signs the desktop app in.
//!
//! Owns: the `/api/web/app-grants` route. Depends on: `app_grant` (the rules), `session`.
use super::common::ErrorBody;
use super::session::WebAuth;
use crate::{app_grant, error::*, state::AppState};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Deserialize, ToSchema)]
pub struct AppGrantRequest {
    /// base64url, without padding, of the SHA-256 of the app's secret.
    pub challenge: String,
}

#[derive(Serialize, ToSchema)]
pub struct AppGrant {
    /// To hand to the app. Single use, for two minutes.
    pub code: String,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(create_app_grant))
}

#[utoipa::path(post, path = "/app-grants", operation_id = "createAppGrant",
    request_body = AppGrantRequest,
    responses((status = 200, body = AppGrant), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn create_app_grant(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    headers: HeaderMap,
    Json(b): Json<AppGrantRequest>,
) -> ApiResult<Json<AppGrant>> {
    a.unlimited()?;
    // Only the page in a browser: an installed app's token lets no other app in.
    if headers.contains_key(header::AUTHORIZATION) {
        return Err(ApiError::forbidden("sign in from the browser"));
    }
    let code = app_grant::grant(&st, a.token_id, &b.challenge).await?;
    Ok(Json(AppGrant { code }))
}
