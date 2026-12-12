//! GitHub integration: one signed webhook per workspace that links branches, pull requests and
//! commits to the issues they name and moves those issues, plus the endpoints that set it up.
//!
//! Owns: `routes`, `webhook_routes` (the part that may face the internet), `Guard`, `prune`.
//! The same rules serve GitLab, whose merge requests and pushes come through the connector
//! registry (ADR 0031).
//! Parts: `webhook` (the request), `secret` (signatures), `payload` (untrusted JSON), `gitlab`
//! (GitLab's JSON), `refs` (which issues), `plan` (what changes), `apply` (reading and writing),
//! `admin` (settings), `rules` (each team's), `store` (the queries of both and of `webhook`).
//! Not allowed: calling GitHub. Nothing here sends a request anywhere.
mod admin;
pub(crate) mod apply;
pub(crate) mod gitlab;
pub(crate) mod payload;
mod plan;
mod refs;
mod rules;
pub(crate) mod secret;
mod store;
mod webhook;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Router;
use uuid::Uuid;
pub use webhook::{Guard, MAX_BODY};

/// How long the hash of a handled delivery refuses its replay.
const DELIVERIES_KEPT_DAYS: i32 = 30;

/// The lock under which what GitHub says is applied to a workspace, on every replica and in the
/// worker, so that two deliveries are never planned on the same rows. Held until committed.
pub(crate) async fn lock(
    pg: &sqlx::PgPool,
    ws: Uuid,
) -> sqlx::Result<sqlx::Transaction<'static, sqlx::Postgres>> {
    let mut lock = pg.begin().await?;
    sqlx::query!(
        r#"SELECT pg_advisory_xact_lock(hashtextextended('github:' || $1::text, 0))::text AS "locked""#,
        ws.to_string()
    )
    .fetch_one(&mut *lock)
    .await?;
    Ok(lock)
}

/// Apply `event` to `ws` under that lock.
pub(crate) async fn apply_locked(
    st: &AppState,
    ws: Uuid,
    provider: &str,
    event: &payload::Event,
) -> ApiResult<apply::Outcome> {
    let turn = st.webhooks.turn(ws);
    let _turn = turn.lock().await;
    let lock = lock(&st.pg, ws).await?;
    let done = apply::apply(st, ws, provider, event).await?;
    lock.commit().await?;
    Ok(done)
}

/// The teams of `ws`, each with its statuses and its rule, as the settings pages show them.
pub(crate) async fn teams_with_rules(st: &AppState, ws: Uuid) -> ApiResult<Vec<serde_json::Value>> {
    rules::teams_with_rules(st, ws).await
}

fn not_connected() -> ApiError {
    ApiError::not_found("GitHub is not connected")
}

/// Settings endpoints and the webhook.
pub fn routes() -> Router<AppState> {
    admin::routes().merge(webhook::routes())
}

/// Only the settings endpoints.
pub(crate) fn admin_routes() -> Router<AppState> {
    admin::routes()
}

/// Only the webhook: what the `WEBHOOK_BIND_ADDR` listener serves. No sign-in, sync or API.
pub fn webhook_routes() -> Router<AppState> {
    webhook::routes()
}

/// Forget deliveries older than the replay window.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM github_deliveries WHERE received_at < now() - make_interval(days => $1)",
        DELIVERIES_KEPT_DAYS
    )
    .execute(pg)
    .await?;
    Ok(())
}
