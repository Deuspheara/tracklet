//! `POST /oauth/token` and `POST /oauth/revoke`: read the form, have `exchange` do it, answer.
//!
//! Owns: `token`, `revoke`, `TokenForm`, `RevokeForm`.
//! Not allowed: reading a cookie; answering a secret anywhere but this response.
use super::{OAuthError, exchange};
use crate::state::AppState;
use crate::throttle::ClientIp;
use axum::{
    Form, Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct TokenForm {
    pub(super) grant_type: Option<String>,
    pub(super) code: Option<String>,
    pub(super) redirect_uri: Option<String>,
    pub(super) code_verifier: Option<String>,
    pub(super) refresh_token: Option<String>,
    pub(super) client_id: Option<String>,
    pub(super) client_secret: Option<String>,
}

/// `POST /oauth/token`.
pub async fn token(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Form(f): Form<TokenForm>,
) -> Response {
    let answer = match f.grant_type.as_deref() {
        Some("authorization_code") => exchange::by_code(&st, &ip, &headers, &f).await,
        Some("refresh_token") => exchange::by_refresh(&st, &ip, &headers, &f).await,
        Some(_) => Err(OAuthError::new(
            "unsupported_grant_type",
            "unsupported grant_type",
        )),
        None => Err(OAuthError::request("grant_type is required")),
    };
    match answer {
        Ok(body) => no_store((StatusCode::OK, Json(body)).into_response()),
        Err(e) => e.into_response(),
    }
}

fn no_store(mut r: Response) -> Response {
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    r
}

#[derive(Deserialize, Default)]
pub struct RevokeForm {
    token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
}

/// `POST /oauth/revoke`: a refresh token ends its family, an access token itself. Always 200
/// for a token that is unknown or not the client's (RFC 7009 2.2).
pub async fn revoke(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Form(f): Form<RevokeForm>,
) -> Response {
    let client = match exchange::caller(
        &st,
        &ip,
        &headers,
        f.client_id.as_deref(),
        f.client_secret.as_deref(),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => return e.into_response(),
    };
    let Some(token) = f.token.as_deref() else {
        return OAuthError::request("token is required").into_response();
    };
    match exchange::revoke(&st, &client, token).await {
        Ok(()) => no_store(StatusCode::OK.into_response()),
        Err(e) => OAuthError::internal(e).into_response(),
    }
}
