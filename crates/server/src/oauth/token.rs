//! The token endpoint (codes and refresh tokens, RFC 6749 with PKCE) and revocation (RFC 7009).
//! Refresh tokens rotate in families: one live access token per family, a reused refresh token
//! ends its family (after a short grace for two requests racing), a reused code ends the family
//! it started.
//!
//! Owns: `token`, `revoke`, `issue_family`, `end_family`. Tables: `oauth_codes`,
//! `oauth_refresh`, `api_tokens` (kind `oauth`).
//! Not allowed: reading a cookie; answering a secret anywhere but this response.
use super::clients::{self, Client};
use super::{OAuthError, verifier_matches};
use crate::state::{AppState, OAUTH_TOKEN, hash_token, new_token};
use crate::throttle::{self, ClientIp};
use axum::{
    Form, Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::Engine as _;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

/// Seconds an access token lives.
pub const ACCESS_SECONDS: i64 = 3_600;
/// Days a refresh token lives after it was issued (each refresh issues a new one).
const REFRESH_DAYS: i32 = 90;
/// Seconds after its use within which a refresh token presented again is two requests racing,
/// not a theft.
const GRACE_SECONDS: i32 = 30;
/// Failed attempts from one address for one client in a window.
const FAILURES: u32 = 30;

#[derive(Deserialize, Default)]
pub struct TokenForm {
    grant_type: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
}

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
async fn caller(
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

/// `POST /oauth/token`.
pub async fn token(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Form(f): Form<TokenForm>,
) -> Response {
    let answer = match f.grant_type.as_deref() {
        Some("authorization_code") => by_code(&st, &ip, &headers, &f).await,
        Some("refresh_token") => by_refresh(&st, &ip, &headers, &f).await,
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

async fn by_code(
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
    let claimed: Option<(Uuid, String, String, String, Uuid, bool)> = sqlx::query_as(
        "UPDATE oauth_codes SET used_at = now()
         WHERE code_hash = $1 AND used_at IS NULL
         RETURNING grant_id, client_id, redirect_uri, code_challenge, family_id,
                   expires_at > now()",
    )
    .bind(hash_token(code))
    .fetch_optional(&mut *tx)
    .await
    .map_err(OAuthError::internal)?;
    let Some((grant, code_client, redirect, challenge, family, alive)) = claimed else {
        // Used before: whatever it gave is ended (RFC 6749 4.1.2).
        let reused: Option<Uuid> =
            sqlx::query_scalar("SELECT family_id FROM oauth_codes WHERE code_hash = $1")
                .bind(hash_token(code))
                .fetch_optional(&mut *tx)
                .await
                .map_err(OAuthError::internal)?;
        if let Some(family) = reused {
            end_family(&mut tx, family)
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

async fn by_refresh(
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
    let found: Option<(Uuid, Uuid, String, bool, bool, bool)> = sqlx::query_as(
        "SELECT r.grant_id, r.family_id, g.client_id, r.used_at IS NOT NULL,
                coalesce(r.used_at > now() - make_interval(secs => $2), false),
                r.expires_at > now()
         FROM oauth_refresh r JOIN oauth_grants g ON g.id = r.grant_id
         WHERE r.token_hash = $1 FOR UPDATE OF r",
    )
    .bind(&hash)
    .bind(f64::from(GRACE_SECONDS))
    .fetch_optional(&mut *tx)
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
            end_children(&mut tx, &hash)
                .await
                .map_err(OAuthError::internal)?;
        } else {
            end_family(&mut tx, family)
                .await
                .map_err(OAuthError::internal)?;
            tx.commit().await.map_err(OAuthError::internal)?;
            return Err(invalid());
        }
    } else {
        sqlx::query("UPDATE oauth_refresh SET used_at = now() WHERE token_hash = $1")
            .bind(&hash)
            .execute(&mut *tx)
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
    let row: Option<(Uuid, Uuid, String, String)> = sqlx::query_as(
        "SELECT account_id, workspace_id, scopes, kind FROM oauth_grants WHERE id = $1",
    )
    .bind(grant)
    .fetch_optional(&mut *tx)
    .await
    .map_err(OAuthError::internal)?;
    let Some((account, workspace, scopes, _kind)) = row else {
        return Err(OAuthError::grant("the grant was revoked"));
    };
    sqlx::query("DELETE FROM api_tokens WHERE family_id = $1 AND kind = $2")
        .bind(family)
        .bind(OAUTH_TOKEN)
        .execute(&mut *tx)
        .await
        .map_err(OAuthError::internal)?;
    let access = new_token("tla");
    sqlx::query(
        "INSERT INTO api_tokens
             (token_hash, account_id, workspace_id, kind, scopes, name, expires_at, grant_id,
              family_id)
         VALUES ($1, $2, $3, $4, $5, 'connected app', now() + make_interval(secs => $6), $7, $8)",
    )
    .bind(hash_token(&access))
    .bind(account)
    .bind(workspace)
    .bind(OAUTH_TOKEN)
    .bind(&scopes)
    .bind(ACCESS_SECONDS as f64)
    .bind(grant)
    .bind(family)
    .execute(&mut *tx)
    .await
    .map_err(OAuthError::internal)?;
    let refresh = new_token("tlrf");
    sqlx::query(
        "INSERT INTO oauth_refresh (token_hash, grant_id, family_id, parent_hash, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5))",
    )
    .bind(hash_token(&refresh))
    .bind(grant)
    .bind(family)
    .bind(parent)
    .bind(REFRESH_DAYS)
    .execute(&mut *tx)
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

/// End the pair issued from refresh token `parent` (its refresh token and the family's access
/// token, which is the newest).
async fn end_children(tx: &mut sqlx::PgConnection, parent: &[u8]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM oauth_refresh WHERE parent_hash = $1")
        .bind(parent)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// End every refresh and access token of `family`.
pub async fn end_family(tx: &mut sqlx::PgConnection, family: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM oauth_refresh WHERE family_id = $1")
        .bind(family)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM api_tokens WHERE family_id = $1")
        .bind(family)
        .execute(&mut *tx)
        .await?;
    Ok(())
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
    let client = match caller(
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
    let hash = hash_token(token);
    let done = async {
        let mut tx = st.pg.begin().await?;
        let family: Option<Uuid> = sqlx::query_scalar(
            "SELECT r.family_id FROM oauth_refresh r JOIN oauth_grants g ON g.id = r.grant_id
             WHERE r.token_hash = $1 AND g.client_id = $2",
        )
        .bind(&hash)
        .bind(&client.id)
        .fetch_optional(&mut *tx)
        .await?;
        match family {
            Some(family) => end_family(&mut tx, family).await?,
            None => {
                sqlx::query(
                    "DELETE FROM api_tokens t USING oauth_grants g
                     WHERE t.token_hash = $1 AND t.kind = $2 AND g.id = t.grant_id
                       AND g.client_id = $3",
                )
                .bind(&hash)
                .bind(OAUTH_TOKEN)
                .bind(&client.id)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await
    }
    .await;
    match done {
        Ok(()) => no_store(StatusCode::OK.into_response()),
        Err(e) => OAuthError::internal(e).into_response(),
    }
}
