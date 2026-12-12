//! Outgoing webhooks: an admin registers an address (or a key or connected app subscribes one,
//! `subscriptions`), and the server posts a signed JSON event
//! there whenever an issue, a comment or a project changes, retrying what is not accepted.
//!
//! Changes are read from the workspace's log (`queue`), so none is lost to a restart; each is
//! stored as a delivery and sent from there (`send`).
//! Owns: `run`, `prune`, `routes`, `EVENTS`. Tables: `webhooks`, `webhook_deliveries`.
//! Not allowed: changing synced rows.
pub(crate) mod address;
mod admin;
mod events;
pub(crate) mod filter;
mod polling;
mod queue;
pub(crate) mod send;
mod store;
pub(crate) mod subscriptions;

pub use admin::routes as admin_routes;

/// The admin page's webhooks and the public API's subscriptions.
pub fn routes() -> axum::Router<AppState> {
    admin_routes().merge(subscriptions::routes())
}
pub(crate) use send::pinned_client;

use crate::state::AppState;
use uuid::Uuid;

/// What a webhook can ask for.
pub const EVENTS: [&str; 3] = ["issue", "comment", "project"];
/// How long a finished delivery stays listed.
const KEPT_MS: i64 = 7 * 86_400_000;
/// Prefix that says what a signing secret is when it turns up somewhere.
const SECRET_PREFIX: &str = "tlwh_";
/// Keeps these secrets apart from the others derived from `SECRET_KEY`.
const SECRET_TAG: &[u8] = b"tracklet.outgoing.webhook.v1";

fn secret_of(key: &str, ws: Uuid, hook: Uuid, salt: &[u8]) -> String {
    crate::github::secret::derive(SECRET_PREFIX, SECRET_TAG, key, ws, hook, salt)
}

/// Queue what changed in `ws` since the last look.
pub async fn collect(st: &AppState, ws: Uuid, now_ms: i64) -> anyhow::Result<usize> {
    queue::collect(st, ws, now_ms).await
}

/// Send every delivery that is due. Answers how many were accepted.
pub async fn deliver(st: &AppState, now_ms: i64) -> anyhow::Result<usize> {
    send::deliver(st, now_ms).await
}

/// One turn of the job: queue every workspace's changes, then send what is due.
pub async fn run(st: &AppState, now_ms: i64) -> anyhow::Result<usize> {
    let workspaces: Vec<Uuid> =
        sqlx::query_scalar("SELECT DISTINCT workspace_id FROM webhooks WHERE enabled")
            .fetch_all(&st.pg)
            .await?;
    for ws in workspaces {
        if let Err(e) = collect(st, ws, now_ms).await {
            tracing::warn!(?e, %ws, "queueing webhook events failed");
        }
    }
    deliver(st, now_ms).await
}

/// Forget deliveries that finished long ago.
pub async fn prune(st: &AppState, now_ms: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM webhook_deliveries WHERE next_at IS NULL AND created_at < $1")
        .bind(now_ms - KEPT_MS)
        .execute(&st.pg)
        .await?;
    Ok(())
}
