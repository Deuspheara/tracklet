//! The desktop app signs in through the browser, with a one-time code bound to a secret only
//! the app holds (PKCE, S256).
//!
//! The app sends the hash of its secret (`challenge`) to the browser; the signed-in page gets a
//! code for it and hands the code back to the app, which redeems it with the secret. Rules: a
//! code lasts two minutes, is spent by the first attempt, and dies with the browser session that
//! made it; the new session keeps how and when that one was opened. Entry points: `grant`,
//! `routes` (`POST /auth/app-grant`), `prune`. Depends on: `signin` (limits), `review`.
mod store;

use crate::{
    auth::BROWSER_SESSION,
    error::{ApiError, ApiResult},
    state::{AppState, hash_token, new_token},
    throttle::{self, ClientIp},
};
use axum::{Json, Router, extract::State, routing::post};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

const LASTS: Duration = Duration::from_secs(2 * 60);
/// The lengths PKCE allows for a secret.
const VERIFIER: std::ops::RangeInclusive<usize> = 43..=128;

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/auth/app-grant", post(redeem))
}

fn invalid() -> ApiError {
    ApiError::bad("invalid or expired code")
}

/// A code for the app behind `challenge`, on behalf of the signed-in `session`. It replaces the
/// one the session asked for before.
pub(crate) async fn grant(st: &AppState, session: Uuid, challenge: &str) -> ApiResult<String> {
    let hashed = URL_SAFE_NO_PAD.decode(challenge);
    if !hashed.is_ok_and(|bytes| bytes.len() == 32) {
        return Err(ApiError::bad("invalid challenge"));
    }
    let code = new_token("ag");
    let seconds = LASTS.as_secs_f64();
    store::put(&st.pg, session, hash_token(&code), challenge, seconds).await?;
    Ok(code)
}

#[derive(Deserialize)]
struct Redeem {
    code: String,
    verifier: String,
}

/// `POST /auth/app-grant`: spend a code and start a session, answered as `/auth/verify` is.
async fn redeem(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(b): Json<Redeem>,
) -> ApiResult<Json<J>> {
    let max = st.cfg.auth_limits.verify_per_ip;
    throttle::allow(&st, &format!("app-grant:ip:{ip}"), max).await?;
    // Spent by this attempt, whatever it shows.
    let (from, challenge) = store::take(&st.pg, hash_token(&b.code))
        .await?
        .ok_or_else(invalid)?;
    let shown = URL_SAFE_NO_PAD.encode(hash_token(&b.verifier));
    if !VERIFIER.contains(&b.verifier.len()) || shown != challenge {
        return Err(invalid());
    }
    let account = store::account_of(&st.pg, from).await?.ok_or_else(invalid)?;
    let limit = crate::review::session_limit(&st, account).await?;
    let session = new_token("sess");
    let hash = hash_token(&session);
    let email = store::open_like(&st.pg, from, hash, BROWSER_SESSION, limit)
        .await?
        .ok_or_else(invalid)?;
    Ok(Json(
        json!({ "session_token": session, "account_id": account, "email": email }),
    ))
}

/// Delete the codes nobody redeemed in time.
pub(crate) async fn prune(pg: &PgPool) -> sqlx::Result<()> {
    store::delete_expired(pg).await
}
