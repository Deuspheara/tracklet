//! The queries of the issue-link component.
//!
//! Owns: the rows `create` and `link` keep. Tables: `sentry_issue_links`.
//! Not allowed: deciding which team or issue may be reached.
use super::request::Asked;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

/// A transaction holding the lock of `key` until it ends.
pub(super) async fn lock(pg: &PgPool, key: &str) -> sqlx::Result<Transaction<'static, Postgres>> {
    let mut lock = pg.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(key)
        .execute(&mut *lock)
        .await?;
    Ok(lock)
}

/// The issue already made for this Sentry issue.
pub(super) async fn made(lock: &mut Transaction<'static, Postgres>, a: &Asked) -> Option<Uuid> {
    sqlx::query_scalar(
        "SELECT issue_id FROM sentry_issue_links
         WHERE connection_id = $1 AND sentry_issue = $2 AND created",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .fetch_optional(&mut **lock)
    .await
    .ok()
    .flatten()
}

pub(super) async fn keep_made(
    lock: &mut Transaction<'static, Postgres>,
    a: &Asked,
    id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO sentry_issue_links
                     (connection_id, sentry_issue, issue_id, workspace_id, project, created)
                 VALUES ($1, $2, $3, $4, $5, true) ON CONFLICT DO NOTHING",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .bind(id)
    .bind(a.at.ws)
    .bind(&a.project)
    .execute(&mut **lock)
    .await?;
    Ok(())
}

pub(super) async fn keep_linked(pg: &PgPool, a: &Asked, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO sentry_issue_links
             (connection_id, sentry_issue, issue_id, workspace_id, project, created)
         VALUES ($1, $2, $3, $4, $5, false) ON CONFLICT DO NOTHING",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .bind(id)
    .bind(a.at.ws)
    .bind(&a.project)
    .execute(pg)
    .await?;
    Ok(())
}
