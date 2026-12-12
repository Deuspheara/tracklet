//! The queries of Sentry's alert action.
//!
//! Owns: the SQL of an alert (`sentry_issue_links`; `connections`, read only).
//! Not allowed: calling Sentry, or deciding what an alert does.
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// The workspace, organisation, installation id and installer of a live connection.
pub(super) async fn installation(
    pg: &PgPool,
    connection: Uuid,
) -> sqlx::Result<Option<(Uuid, String, String, Uuid)>> {
    sqlx::query_as(
        "SELECT workspace_id, account, external_id, created_by FROM connections
         WHERE id = $1 AND provider = 'sentry' AND revoked_at IS NULL",
    )
    .bind(connection)
    .fetch_optional(pg)
    .await
}

/// Held until the transaction ends.
pub(super) async fn lock(tx: &mut PgConnection, key: &str) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(key)
        .execute(tx)
        .await?;
    Ok(())
}

pub(super) async fn is_linked(
    tx: &mut PgConnection,
    connection: Uuid,
    issue: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sentry_issue_links
                        WHERE connection_id = $1 AND sentry_issue = $2)",
    )
    .bind(connection)
    .bind(issue)
    .fetch_one(tx)
    .await
}

/// A link to an issue this server filed.
pub(super) async fn record_link(
    tx: &mut PgConnection,
    connection: Uuid,
    sentry_issue: &str,
    issue: Uuid,
    ws: Uuid,
    project: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO sentry_issue_links
             (connection_id, sentry_issue, issue_id, workspace_id, project, created)
         VALUES ($1, $2, $3, $4, $5, true) ON CONFLICT DO NOTHING",
    )
    .bind(connection)
    .bind(sentry_issue)
    .bind(issue)
    .bind(ws)
    .bind(project)
    .execute(tx)
    .await?;
    Ok(())
}
