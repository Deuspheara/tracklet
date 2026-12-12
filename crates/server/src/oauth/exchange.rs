//! What the token and revocation routes do (RFC 6749 with PKCE, RFC 7009). Refresh tokens
//! rotate in families: one live access token per family, a reused refresh token ends its family
//! (after a short grace for two requests racing), a reused code ends the family it started.
//!
//! Owns: `caller`, `by_code`, `by_refresh`, `revoke`, the lifetimes of tokens.
//! Not allowed: answering HTTP, or a query of its own (see `store`).
use super::clients::{self, Client};
use super::token::TokenForm;
use super::{OAuthError, store, verifier_matches};
use crate::state::{AppState, hash_token, new_token};
use crate::throttle;
use axum::http::{HeaderMap, header};
use base64::Engine as _;
use serde_json::json;
use uuid::Uuid;

/// Seconds an access token lives.
pub const ACCESS_SECONDS: i64 = 3_600;
/// Days a refresh token lives after it was issued (each refresh issues a new one).
const REFRESH_DAYS: i32 = 90;
/// Seconds after its use within which a refresh token presented again is two requests racing,
/// not a theft.
const GRACE_SECONDS: i32 = 5;
/// Failed attempts from one address for one client in a window.
const FAILURES: u32 = 30;

/// The client's id and secret, from Basic authentication or the body.
fn credentials(
    headers: &HeaderMap,
    id: Option<&str>,
    secret: Option<&str>,
) -> (Option<String>, Option<String>) {
    let basic = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
        .and_then(|b| {
            base64::engine::general_purpose::STANDARD
                .decode(b.trim())
                .ok()
        })
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|pair| {
            let (id, secret) = pair.split_once(':')?;
            let decode = |s: &str| {
                url::form_urlencoded::parse(format!("x={s}").as_bytes())
                    .next()
                    .map(|(_, v)| v.into_owned())
            };
            Some((decode(id)?, decode(secret)?))
        });
    match basic {
        Some((id, secret)) => (Some(id), Some(secret)),
        None => (id.map(str::to_string), secret.map(str::to_string)),
    }
}

/// The calling client, authenticated when it is confidential.
pub(super) async fn caller(
    st: &AppState,
    ip: &str,
    headers: &HeaderMap,
    id: Option<&str>,
    secret: Option<&str>,
) -> Result<Client, OAuthError> {
    let (id, secret) = credentials(headers, id, secret);
    let id = id.ok_or_else(|| OAuthError::client("client_id is required"))?;
    let client = match clients::find(st, &id, ip).await {
        Ok(c) => c,
        Err(clients::Unknown::Unavailable) => return Err(OAuthError::unavailable()),
        Err(clients::Unknown::NoSuchClient) => {
            failed(st, ip, &id).await?;
            return Err(OAuthError::client("unknown client"));
        }
    };
    if !client.secret_is(secret.as_deref()) {
        failed(st, ip, &id).await?;
        return Err(OAuthError::client("the client could not be authenticated"));
    }
    Ok(client)
}

/// Count a failure of `client` from `ip`: only that pair is ever slowed down.
async fn failed(st: &AppState, ip: &str, client: &str) -> Result<(), OAuthError> {
    let bucket = format!("oauth:fail:{ip}:{}", hex(&hash_token(client)[..8]));
    throttle::allow_per(st, &bucket, FAILURES, 600)
        .await
        .map_err(|_| OAuthError::slow_down())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub(super) async fn by_code(
    st: &AppState,
    ip: &str,
    headers: &HeaderMap,
    f: &TokenForm,
) -> Result<serde_json::Value, OAuthError> {
    let client = caller(
        st,
        ip,
        headers,
        f.client_id.as_deref(),
        f.client_secret.as_deref(),
    )
    .await?;
    let code = f
        .code
        .as_deref()
        .ok_or_else(|| OAuthError::request("code is required"))?;
    let verifier = f
        .code_verifier
        .as_deref()
        .ok_or_else(|| OAuthError::request("code_verifier is required"))?;
    let invalid = || OAuthError::grant("the code is invalid, expired or used");
    let mut tx = st.pg.begin().await.map_err(OAuthError::internal)?;
    // Claimed atomically: a code is used once.
    let claimed = store::claim_code(&mut tx, &hash_token(code))
        .await
        .map_err(OAuthError::internal)?;
    let Some((grant, code_client, redirect, challenge, family, alive)) = claimed else {
        // Used before: whatever it gave is ended (RFC 6749 4.1.2).
        let reused = store::code_family(&mut tx, &hash_token(code))
            .await
            .map_err(OAuthError::internal)?;
        if let Some(family) = reused {
            store::end_family(&mut tx, family)
                .await
                .map_err(OAuthError::internal)?;
            tx.commit().await.map_err(OAuthError::internal)?;
        }
        return Err(invalid());
    };
    let same_redirect = f.redirect_uri.as_deref() == Some(redirect.as_str());
    if !alive
        || code_client != client.id
        || !same_redirect
        || !verifier_matches(verifier, &challenge)
    {
        tx.commit().await.map_err(OAuthError::internal)?;
        return Err(invalid());
    }
    let body = issue(&mut tx, grant, family, None).await?;
    tx.commit().await.map_err(OAuthError::internal)?;
    Ok(body)
}

pub(super) async fn by_refresh(
    st: &AppState,
    ip: &str,
    headers: &HeaderMap,
    f: &TokenForm,
) -> Result<serde_json::Value, OAuthError> {
    let client = caller(
        st,
        ip,
        headers,
        f.client_id.as_deref(),
        f.client_secret.as_deref(),
    )
    .await?;
    let presented = f
        .refresh_token
        .as_deref()
        .ok_or_else(|| OAuthError::request("refresh_token is required"))?;
    let hash = hash_token(presented);
    let invalid = || OAuthError::grant("the refresh token is invalid, expired or revoked");
    let mut tx = st.pg.begin().await.map_err(OAuthError::internal)?;
    let found = store::lock_refresh(&mut tx, &hash, GRACE_SECONDS)
        .await
        .map_err(OAuthError::internal)?;
    let Some((grant, family, owner, used, in_grace, alive)) = found else {
        return Err(invalid());
    };
    // Bound to its client: another client holding it is refused, and changes nothing.
    if owner != client.id {
        return Err(invalid());
    }
    if !alive {
        return Err(invalid());
    }
    if used {
        if in_grace {
            // Two requests racing: the pair the first one got ends, so one branch lives.
            store::end_children(&mut tx, &hash)
                .await
                .map_err(OAuthError::internal)?;
        } else {
            store::end_family(&mut tx, family)
                .await
                .map_err(OAuthError::internal)?;
            tx.commit().await.map_err(OAuthError::internal)?;
            return Err(invalid());
        }
    } else {
        store::use_refresh(&mut tx, &hash)
            .await
            .map_err(OAuthError::internal)?;
    }
    let body = issue(&mut tx, grant, family, Some(&hash)).await?;
    tx.commit().await.map_err(OAuthError::internal)?;
    Ok(body)
}

/// A new access and refresh token for `grant` in `family` (the family's older access tokens
/// end): the token response.
async fn issue(
    tx: &mut sqlx::PgConnection,
    grant: Uuid,
    family: Uuid,
    parent: Option<&[u8]>,
) -> Result<serde_json::Value, OAuthError> {
    let row = store::grant_of(tx, grant)
        .await
        .map_err(OAuthError::internal)?;
    let Some((account, workspace, scopes, _kind)) = row else {
        return Err(OAuthError::grant("the grant was revoked"));
    };
    store::delete_access(tx, family)
        .await
        .map_err(OAuthError::internal)?;
    let access = new_token("tla");
    let held = store::NewAccess {
        token_hash: hash_token(&access),
        account,
        workspace,
        scopes: &scopes,
        seconds: ACCESS_SECONDS,
        grant,
        family,
    };
    store::keep_access(tx, held)
        .await
        .map_err(OAuthError::internal)?;
    let refresh = new_token("tlrf");
    let held = hash_token(&refresh);
    store::keep_refresh(tx, &held, grant, family, parent, REFRESH_DAYS)
        .await
        .map_err(OAuthError::internal)?;
    Ok(json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": ACCESS_SECONDS,
        "refresh_token": refresh,
        "scope": scopes,
        "workspace_id": workspace,
    }))
}

/// A refresh token ends its family, an access token itself; another client's is left alone.
pub(super) async fn revoke(st: &AppState, client: &Client, token: &str) -> sqlx::Result<()> {
    let hash = hash_token(token);
    let mut tx = st.pg.begin().await?;
    match store::refresh_family(&mut tx, &hash, &client.id).await? {
        Some(family) => store::end_family(&mut tx, family).await?,
        None => store::delete_access_token(&mut tx, &hash, &client.id).await?,
    }
    tx.commit().await
}
