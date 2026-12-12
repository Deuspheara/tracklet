//! The queries behind Slack's request addresses.
//!
//! Owns: the SQL of `slack` (`slack_requests`; `connections` and `workspaces_index`, read only).
//! Not allowed: calling Slack, or deciding what a request does.
use sqlx::PgPool;
use uuid::Uuid;

/// False when the request's key was recorded before.
pub(super) async fn record(pg: &PgPool, hash: Vec<u8>) -> sqlx::Result<bool> {
    let done =
        sqlx::query("INSERT INTO slack_requests (key_hash) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(hash)
            .execute(pg)
            .await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn prune(pg: &PgPool, minutes: i32) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM slack_requests WHERE seen_at < now() - make_interval(mins => $1)")
        .bind(minutes)
        .execute(pg)
        .await?;
    Ok(())
}

/// The live connection of a Slack workspace, and the workspace here.
pub(super) async fn connection_of(pg: &PgPool, team: &str) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    sqlx::query_as(
        "SELECT id, workspace_id FROM connections
         WHERE provider = 'slack' AND external_id = $1 AND revoked_at IS NULL",
    )
    .bind(team)
    .fetch_optional(pg)
    .await
}

pub(super) async fn slug(pg: &PgPool, ws: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
        .bind(ws)
        .fetch_optional(pg)
        .await
}
