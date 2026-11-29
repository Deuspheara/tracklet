use crate::{config::Config, error::*, hub::Hub, mail::Mailer, ratelimit::RateLimiter};
use axum::{extract::FromRequestParts, http::request::Parts};
use base64::Engine as _;
use bus::Bus;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::Arc;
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
}

impl Authed {
    /// Personal and agent tokens can be revoked from Settings while a connection is open.
    pub fn is_api_token(&self) -> bool {
        self.kind != "session"
    }

    /// Refuses a sign-in that is limited to one workspace (the review account's): it makes and
    /// joins no workspace and leaves no key behind.
    pub fn unlimited(&self) -> ApiResult<()> {
        if self.kind == "session" && self.workspace_lock.is_some() {
            return Err(ApiError::forbidden(
                "this sign-in is limited to one workspace",
            ));
        }
        Ok(())
    }
}

impl AppState {
    pub async fn authenticate(&self, token: &str) -> ApiResult<Authed> {
        let h = hash_token(token);
        let r = sqlx::query!(
            r#"SELECT id, account_id, workspace_id, kind, scopes,
                      (last_used_at IS NULL OR last_used_at < now() - interval '1 minute') AS "stale!"
               FROM api_tokens WHERE token_hash = $1 AND (expires_at IS NULL OR expires_at > now())"#,
            h
        )
            .fetch_optional(&self.pg)
            .await?
            .ok_or_else(ApiError::unauthorized)?;
        if !self.limiter.allow(&h) {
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
        }
        Ok(Authed {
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
        };
        let p = self.engine.principal(&ctx).await?;
        if p.role.is_none() {
            return Err(ApiError::forbidden("not a member of this workspace"));
        }
        Ok(ctx)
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
        state.authenticate(token).await
    }
}
