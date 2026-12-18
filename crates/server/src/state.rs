use crate::authz;
use crate::sync_room::SyncRoom;
use crate::{config::Config, error::*, hub::Hub, mail::Mailer, ratelimit::RateLimiter};
use axum::{extract::FromRequestParts, http::request::Parts};
use base64::Engine as _;
use bus::Bus;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::Scope;
use sync_server::{AuthCtx, Engine, PgStore, Scopes};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub pg: PgPool,
    pub store: PgStore,
    pub engine: Arc<Engine>,
    pub hub: Arc<Hub>,
    pub bus: Arc<dyn Bus>,
    pub limiter: Arc<RateLimiter>,
    /// Room for the changes sync clients have sent and the engine has not applied.
    pub sync_room: Arc<SyncRoom>,
    pub mailer: Mailer,
    pub metrics: Option<metrics_exporter_prometheus::PrometheusHandle>,
    pub blobs: Option<Arc<crate::snapshots::Blobs>>,
    pub webhooks: Arc<crate::github::Guard>,
    /// What the browser app's API keeps between requests.
    pub web: Arc<crate::web::WebState>,
    /// The GitHub App and the way to Temporal, where the server was given them.
    pub integrations: Arc<crate::integrations::Integrations>,
    /// Calls to the model API, reusing connections.
    pub http: reqwest::Client,
}

pub fn hash_token(t: &str) -> Vec<u8> {
    Sha256::digest(t.as_bytes()).to_vec()
}

pub fn new_token(prefix: &str) -> String {
    let mut b = Vec::with_capacity(32);
    b.extend_from_slice(Uuid::new_v4().as_bytes());
    b.extend_from_slice(Uuid::new_v4().as_bytes());
    format!(
        "{prefix}_{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
    )
}

/// A resolved bearer token.
#[derive(Clone, Debug)]
pub struct Authed {
    pub account_id: Uuid,
    pub scopes: Scopes,
    pub token_hash: Vec<u8>,
    /// Tokens may be pinned to one workspace.
    pub workspace_lock: Option<Uuid>,
    pub kind: String,
    /// Public id of the token row (what Settings lists and revokes).
    pub token_id: Uuid,
    /// The OAuth grant behind the token: an access token's, or the grant a gate run acts for.
    pub grant: Option<GrantRef>,
}

/// An OAuth grant, as far as a request needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantRef {
    pub id: Uuid,
    pub kind: GrantKind,
}

/// What a grant is for (ADR 0027).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantKind {
    /// An automation platform: writes like a personal key.
    Automation,
    /// An AI assistant: reads, and writes only through the agent gate.
    Assistant,
}

impl GrantKind {
    pub fn as_str(self) -> &'static str {
        match self {
            GrantKind::Automation => "automation",
            GrantKind::Assistant => "assistant",
        }
    }

    /// As stored; anything else is the narrower kind.
    pub fn stored(text: &str) -> GrantKind {
        match text {
            "automation" => GrantKind::Automation,
            _ => GrantKind::Assistant,
        }
    }
}

/// The kind of an OAuth access token's row in `api_tokens`.
pub const OAUTH_TOKEN: &str = "oauth";

/// Whether an OAuth access token of a `kind` grant may call `method path` (`path` is the
/// route's pattern when known). Decided here once, not by each route: everything outside these
/// answers 403, so a grant cannot open the WebSocket, mint keys or invitations, or write around
/// the gate.
pub fn oauth_allows(kind: GrantKind, method: &axum::http::Method, path: &str) -> bool {
    use axum::http::Method;
    if path == "/mcp" || path == "/mcp/readonly" {
        return true;
    }
    let Some(rest) = path.strip_prefix("/api/v1/") else {
        return false;
    };
    let reading = *method == Method::GET || *method == Method::HEAD;
    match kind {
        GrantKind::Automation => true,
        GrantKind::Assistant => {
            reading || (*method == Method::POST && rest.starts_with("ai/tools/"))
        }
    }
}

impl Authed {
    /// Personal and agent tokens can be revoked from Settings while a connection is open.
    pub fn is_api_token(&self) -> bool {
        self.kind != "session"
    }

    /// An OAuth access token's grant.
    pub fn oauth_grant(&self) -> Option<GrantRef> {
        self.grant.filter(|_| self.kind == OAUTH_TOKEN)
    }

    /// Refuses an OAuth access token outside what its grant may call (`oauth_allows`).
    pub fn allowed_at(&self, method: &axum::http::Method, path: &str) -> ApiResult<()> {
        match self.oauth_grant() {
            Some(g) if !oauth_allows(g.kind, method, path) => Err(ApiError::forbidden(
                "this connected app may not use this address",
            )),
            _ => Ok(()),
        }
    }

    /// Refuses API keys, agent tokens and connected apps: what brings someone or something new
    /// into a workspace outlives the key that did it, so it takes a person who signed in.
    pub fn signed_in(&self) -> ApiResult<()> {
        if self.kind != "session" {
            return Err(ApiError::forbidden("sign in to do this"));
        }
        Ok(())
    }

    /// Refuses a sign-in that is limited to one workspace (the review account's): it makes and
    /// joins no workspace and leaves no key behind.
    pub fn unlimited(&self) -> ApiResult<()> {
        self.signed_in()?;
        if self.workspace_lock.is_some() {
            return Err(ApiError::forbidden(
                "this sign-in is limited to one workspace",
            ));
        }
        Ok(())
    }
}

impl AppState {
    /// Whether the database answers, for the health check.
    pub(crate) async fn database_answers(&self) -> bool {
        sqlx::query_scalar!("SELECT 1")
            .fetch_one(&self.pg)
            .await
            .is_ok()
    }

    pub async fn authenticate(&self, token: &str) -> ApiResult<Authed> {
        let h = hash_token(token);
        let r = sqlx::query!(
            r#"SELECT t.id, t.account_id, t.workspace_id, t.kind, t.scopes, t.grant_id,
                      g.kind AS "grant_kind?",
                      (t.last_used_at IS NULL OR t.last_used_at < now() - interval '1 minute') AS "stale!"
               FROM api_tokens t LEFT JOIN oauth_grants g ON g.id = t.grant_id
               WHERE t.token_hash = $1 AND (t.expires_at IS NULL OR t.expires_at > now())"#,
            h
        )
            .fetch_optional(&self.pg)
            .await?
            .ok_or_else(ApiError::unauthorized)?;
        let grant = match (r.grant_id, r.grant_kind.as_deref()) {
            (Some(id), Some(kind)) => Some(GrantRef {
                id,
                kind: GrantKind::stored(kind),
            }),
            // A token naming a grant that is gone is gone with it.
            (Some(_), None) => return Err(ApiError::unauthorized()),
            _ => None,
        };
        let limiter_key = match grant {
            Some(g) => [b"grant:".as_slice(), g.id.as_bytes()].concat(),
            None => h.clone(),
        };
        if !self.limiter.allow(&limiter_key) {
            return Err(ApiError(
                axum::http::StatusCode::TOO_MANY_REQUESTS,
                "rate limit exceeded".into(),
            ));
        }
        if r.stale {
            // Coarse on purpose: at most one write per token per minute.
            // A phone's session lives while the phone is used: it ends 90 days after its last.
            sqlx::query!(
                "UPDATE api_tokens SET last_used_at = now(),
                     expires_at = CASE WHEN kind = 'session' AND name <> $2
                                       THEN now() + interval '90 days' ELSE expires_at END
                 WHERE token_hash = $1",
                h,
                crate::auth::BROWSER_SESSION
            )
            .execute(&self.pg)
            .await?;
            if let Some(g) = grant {
                sqlx::query("UPDATE oauth_grants SET last_used_at = now() WHERE id = $1")
                    .bind(g.id)
                    .execute(&self.pg)
                    .await?;
            }
        }
        Ok(Authed {
            grant,
            token_id: r.id,
            account_id: r.account_id,
            scopes: Scopes::parse(&r.scopes),
            token_hash: h,
            workspace_lock: r.workspace_id,
            kind: r.kind,
        })
    }

    /// Does the token still exist and is it unexpired? The database is the single source of truth, so
    /// every replica answers the same the moment a revocation commits.
    pub async fn token_alive(&self, id: Uuid) -> ApiResult<bool> {
        Ok(sqlx::query!(
            r#"SELECT EXISTS(SELECT 1 FROM api_tokens WHERE id = $1 AND (expires_at IS NULL OR expires_at > now())) AS "alive!""#,
            id
        )
        .fetch_one(&self.pg)
        .await?
        .alive)
    }

    /// Context for acting inside `ws`: the token must be allowed there and the account a member.
    pub async fn ctx_for(&self, a: &Authed, ws: Uuid) -> ApiResult<AuthCtx> {
        if a.workspace_lock.is_some_and(|l| l != ws) {
            return Err(ApiError::forbidden("token is scoped to another workspace"));
        }
        let ctx = AuthCtx {
            user_id: a.account_id,
            workspace_id: ws,
            scopes: a.scopes,
            system: false,
            // Sessions are the person themself; a key's or grant's changes are recorded as such.
            token: a.is_api_token().then_some(a.token_id),
        };
        let p = self.engine.principal(&ctx).await?;
        if !authz::is_member(p.role) {
            return Err(ApiError::forbidden("not a member of this workspace"));
        }
        Ok(ctx)
    }

    /// [`ctx_for`](Self::ctx_for) for reading: the token must also carry the read scope.
    pub async fn ctx_for_read(&self, a: &Authed, ws: Uuid) -> ApiResult<AuthCtx> {
        authz::require_scope(a.scopes, Scope::Read, "token lacks read scope")?;
        self.ctx_for(a, ws).await
    }
}

impl FromRequestParts<AppState> for Authed {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or_else(ApiError::unauthorized)?;
        let a = state.authenticate(token).await?;
        let path = parts
            .extensions
            .get::<axum::extract::MatchedPath>()
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| parts.uri.path().to_string());
        a.allowed_at(&parts.method, &path)?;
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Method;

    #[test]
    fn oauth_tokens_reach_the_public_api_and_mcp_only() {
        for kind in [GrantKind::Automation, GrantKind::Assistant] {
            assert!(oauth_allows(kind, &Method::POST, "/mcp"));
            assert!(oauth_allows(kind, &Method::GET, "/api/v1/issues"));
            for (m, p) in [
                (Method::GET, "/sync/ws/{ws}"),
                (Method::POST, "/workspaces/{id}/agents"),
                (Method::POST, "/workspaces/{id}/tokens"),
                (Method::POST, "/workspaces/{id}/invitations"),
                (Method::POST, "/invitations/accept"),
                (Method::POST, "/workspaces"),
                (Method::GET, "/me"),
                (Method::GET, "/api/web/session"),
                (Method::POST, "/api/attachments/{ws}"),
                (Method::GET, "/workspaces/{id}/webhooks"),
            ] {
                assert!(!oauth_allows(kind, &m, p), "{kind:?} {m} {p}");
            }
        }
        let a = GrantKind::Automation;
        assert!(oauth_allows(a, &Method::POST, "/api/v1/issues"));
        assert!(oauth_allows(a, &Method::POST, "/api/v1/webhooks"));
        let s = GrantKind::Assistant;
        assert!(!oauth_allows(s, &Method::POST, "/api/v1/issues"));
        assert!(!oauth_allows(s, &Method::PATCH, "/api/v1/issues/{id}"));
        assert!(!oauth_allows(s, &Method::DELETE, "/api/v1/webhooks/{id}"));
        assert!(!oauth_allows(s, &Method::POST, "/api/v1/webhooks"));
        assert!(oauth_allows(s, &Method::POST, "/api/v1/ai/tools/{tool}"));
        assert!(oauth_allows(s, &Method::GET, "/api/v1/ai/calls/{id}"));
    }
}
