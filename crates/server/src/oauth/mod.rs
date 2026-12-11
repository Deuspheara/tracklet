//! Tracklet as an OAuth 2.1 provider (ADR 0027): metadata, authorization with PKCE and consent,
//! tokens with rotating refresh families, revocation and client registration. Access tokens are
//! `api_tokens` rows of kind `oauth`, so the rest of the server reads them like keys, within
//! what `state::oauth_allows` lets their grant call.
//!
//! Owns: `routes`, `prune`, `revoke_grant`, `OAuthError`. Parts: `clients` (who may ask),
//! `authorize` (the request and the consent's answer), `token` (tokens and revocation),
//! `metadata` (RFC 8414, RFC 9728), `grants` (what a person allowed).
//! Tables: `oauth_clients`, `oauth_requests`, `oauth_codes`, `oauth_grants`, `oauth_refresh`.
//! Not allowed: reading the browser's cookie on any `/oauth/*` route.
pub mod authorize;
pub mod clients;
pub mod grants;
pub mod metadata;
pub mod token;

use crate::state::{AppState, GrantKind};
use crate::throttle::{self, ClientIp};
use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine as _;
use serde_json::json;
use sha2::{Digest, Sha256};
use sync_server::{Scope, Scopes};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/.well-known/oauth-authorization-server",
            get(metadata::authorization_server),
        )
        .route(
            "/.well-known/oauth-protected-resource",
            get(metadata::protected_resource),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(metadata::protected_mcp),
        )
        .route("/oauth/authorize", get(authorize::authorize))
        .route("/oauth/token", post(token::token))
        .route("/oauth/revoke", post(token::revoke))
        .route("/oauth/register", post(register))
        .merge(grants::routes())
}

/// An error of the token or registration endpoints (RFC 6749 5.2).
#[derive(Debug)]
pub struct OAuthError {
    status: StatusCode,
    code: &'static str,
    description: String,
}

impl OAuthError {
    pub fn new(code: &'static str, description: impl Into<String>) -> Self {
        OAuthError {
            status: StatusCode::BAD_REQUEST,
            code,
            description: description.into(),
        }
    }
    pub fn request(d: &str) -> Self {
        Self::new("invalid_request", d)
    }
    pub fn grant(d: &str) -> Self {
        Self::new("invalid_grant", d)
    }
    pub fn client(d: &str) -> Self {
        OAuthError {
            status: StatusCode::UNAUTHORIZED,
            ..Self::new("invalid_client", d)
        }
    }
    pub fn slow_down() -> Self {
        OAuthError {
            status: StatusCode::TOO_MANY_REQUESTS,
            ..Self::new("slow_down", "too many attempts, try again later")
        }
    }
    pub fn unavailable() -> Self {
        OAuthError {
            status: StatusCode::SERVICE_UNAVAILABLE,
            ..Self::new("temporarily_unavailable", "try again later")
        }
    }
    pub fn internal(e: impl std::fmt::Display) -> Self {
        tracing::error!(error = %e, "oauth");
        OAuthError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            ..Self::new("server_error", "something went wrong")
        }
    }
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        let mut r = (
            self.status,
            Json(json!({ "error": self.code, "error_description": self.description })),
        )
            .into_response();
        r.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
        r
    }
}

/// Whether `verifier` (43 to 128 unreserved characters) hashes to the S256 `challenge`.
pub fn verifier_matches(verifier: &str, challenge: &str) -> bool {
    let shaped = (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b));
    let computed = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(Sha256::digest(verifier.as_bytes()));
    shaped && computed == challenge
}

/// The scopes `asked` names, or why not. Nothing asked is `read`. Space separated (RFC 6749);
/// commas are taken too, because some platforms join a list of scopes with them.
pub fn asked_scopes(asked: Option<&str>) -> Result<Scopes, &'static str> {
    let words: Vec<&str> = asked
        .unwrap_or("")
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return Ok(Scopes::READ_ONLY);
    }
    let mut scopes = Scopes::NONE;
    for w in words {
        let scope = Scope::ALL
            .into_iter()
            .find(|s| s.as_str() == w)
            .ok_or("unknown scope: ask for read, comment, write or webhooks")?;
        scopes = scopes.with(scope);
    }
    Ok(scopes)
}

/// What a grant of `kind` may hold of `scopes`: an assistant reads, or reads and writes, and
/// never subscribes (the gate knows no commenting alone).
pub fn allowed_scopes(kind: GrantKind, scopes: Scopes) -> Scopes {
    match kind {
        GrantKind::Automation => scopes,
        GrantKind::Assistant if scopes.has(Scope::Write) => Scopes::FULL,
        GrantKind::Assistant => Scopes::READ_ONLY,
    }
}

/// Dynamic registrations from one address in an hour.
const REGISTRATIONS: u32 = 20;

/// `POST /oauth/register` (RFC 7591): public clients only, while it is switched on.
async fn register(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(asked): Json<clients::DynamicRequest>,
) -> Response {
    if !st.cfg.oauth_dynamic_registration {
        return OAuthError {
            status: StatusCode::FORBIDDEN,
            ..OAuthError::new("access_denied", "this server does not register clients")
        }
        .into_response();
    }
    if throttle::allow_per(&st, &format!("oauth:register:{ip}"), REGISTRATIONS, 3600)
        .await
        .is_err()
    {
        return OAuthError::slow_down().into_response();
    }
    match clients::register_dynamic(&st, &asked).await {
        Ok(c) => (
            StatusCode::CREATED,
            Json(json!({
                "client_id": c.id,
                "client_name": c.name,
                "redirect_uris": c.redirect_uris,
                "token_endpoint_auth_method": "none",
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
            })),
        )
            .into_response(),
        Err(why) => OAuthError::new("invalid_client_metadata", why).into_response(),
    }
}

/// End grant `id` of `account`: its families, access tokens, gate run tokens and webhook
/// subscriptions, in one transaction. Whether there was one.
pub async fn revoke_grant(st: &AppState, account: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let mut tx = st.pg.begin().await?;
    // Calls still waiting for a person cannot act without the grant: close them.
    sqlx::query(
        "UPDATE ai_approvals SET status = 'void'
         WHERE status = 'pending'
           AND call_id IN (SELECT id FROM ai_tool_calls WHERE grant_id = $1)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE ai_tool_calls SET status = 'expired', finished_at = now()
         WHERE grant_id = $1 AND status IN ('proposed', 'waiting')",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // Tokens, codes, refresh tokens and subscriptions go with the grant (foreign keys).
    let gone = sqlx::query("DELETE FROM oauth_grants WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(gone.rows_affected() > 0)
}

/// Forget what has expired: requests, codes, refresh tokens, and clients that registered
/// themselves or were read from their document and never got a grant within a day.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM oauth_requests WHERE expires_at < now() - interval '1 hour'")
        .execute(pg)
        .await?;
    sqlx::query("DELETE FROM oauth_codes WHERE expires_at < now() - interval '1 day'")
        .execute(pg)
        .await?;
    sqlx::query("DELETE FROM oauth_refresh WHERE expires_at < now()")
        .execute(pg)
        .await?;
    sqlx::query(
        "DELETE FROM oauth_clients c WHERE c.registration = 'dynamic'
           AND c.created_at < now() - interval '1 day'
           AND NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = c.client_id)",
    )
    .execute(pg)
    .await?;
    // A document read again is fresh again, and a request still open keeps its client.
    sqlx::query(
        "DELETE FROM oauth_clients c WHERE c.registration = 'metadata'
           AND c.fetched_at < now() - interval '1 day'
           AND NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = c.client_id)
           AND NOT EXISTS (SELECT 1 FROM oauth_requests r
                           WHERE r.client_id = c.client_id AND r.expires_at > now())",
    )
    .execute(pg)
    .await?;
    // A grant nobody used for 90 days ends.
    sqlx::query(
        "DELETE FROM oauth_grants
         WHERE coalesce(last_used_at, created_at) < now() - interval '90 days'",
    )
    .execute(pg)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_takes_s256_of_a_well_formed_verifier_only() {
        // BASE64URL(SHA256(verifier)), worked out separately.
        let verifier = "dBjftJeZ4CVP-mJ92K1VXXGNqnaWBe_oBbPDuNLvC9k";
        let challenge = "7fQHVn5keMKT-NYj7exbzpFi3CEqcY9NkvELBpqEag4";
        assert!(verifier_matches(verifier, challenge));
        assert!(!verifier_matches(verifier, verifier));
        assert!(!verifier_matches("short", challenge));
    }

    #[test]
    fn assistants_read_or_write_and_never_subscribe() {
        let asked = asked_scopes(Some("read webhooks")).unwrap();
        assert!(asked.has(Scope::Webhooks));
        let kept = allowed_scopes(GrantKind::Assistant, asked);
        assert_eq!(kept, Scopes::READ_ONLY);
        let comment = asked_scopes(Some("comment")).unwrap();
        assert_eq!(
            allowed_scopes(GrantKind::Assistant, comment),
            Scopes::READ_ONLY
        );
        let write = asked_scopes(Some("write")).unwrap();
        assert_eq!(allowed_scopes(GrantKind::Assistant, write), Scopes::FULL);
        assert_eq!(allowed_scopes(GrantKind::Automation, asked), asked);
        assert_eq!(asked_scopes(None).unwrap(), Scopes::READ_ONLY);
        assert!(asked_scopes(Some("admin")).is_err());
    }
}
