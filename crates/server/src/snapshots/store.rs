//! The queries behind snapshots and compaction.
//!
//! Owns: the SQL of `snapshots` (its table; `entities`, `sync_actions` and the catalog, read only).
//! Not allowed: routes, or object storage.
use sqlx::PgPool;
use uuid::Uuid;

/// The teams and users of a workspace, as sync groups.
pub(super) async fn teams_and_users(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM entities WHERE workspace_id = $1 AND model IN ('team','user')",
        ws
    )
    .fetch_all(pg)
    .await
}

pub(super) struct Written<'a> {
    pub(super) workspace: Uuid,
    pub(super) group: Uuid,
    pub(super) sync_id: i64,
    pub(super) key: &'a str,
    pub(super) rows: i64,
}

pub(super) async fn note(pg: &PgPool, s: Written<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO snapshots (workspace_id, group_id, sync_id, object_key, rows) VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        s.workspace,
        s.group,
        s.sync_id,
        s.key,
        s.rows
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// The newest log entry older than `cutoff`, else 0.
pub(super) async fn last_before(pg: &PgPool, ws: Uuid, cutoff: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(sync_id), 0) AS "s!" FROM sync_actions WHERE workspace_id = $1 AND created_at < $2"#,
        ws,
        cutoff
    )
    .fetch_one(pg)
    .await
}

pub(super) struct Newest {
    pub(super) sync_id: i64,
    pub(super) object_key: String,
    pub(super) rows: i64,
}

pub(super) async fn newest(pg: &PgPool, ws: Uuid, group: Uuid) -> sqlx::Result<Option<Newest>> {
    sqlx::query_as!(
        Newest,
        "SELECT sync_id, object_key, rows FROM snapshots WHERE workspace_id = $1 AND group_id = $2 ORDER BY sync_id DESC LIMIT 1",
        ws,
        group
    )
    .fetch_optional(pg)
    .await
}

/// Drop the note of a file that is gone.
pub(super) async fn forget(pg: &PgPool, ws: Uuid, key: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM snapshots WHERE workspace_id = $1 AND object_key = $2")
        .bind(ws)
        .bind(key)
        .execute(pg)
        .await?;
    Ok(())
}

/// Whether the tables that counting the unused files reads are there.
pub(super) async fn has_tables(pg: &PgPool) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT to_regclass('workspace_sync_state') IS NOT NULL \
         AND to_regclass('entities') IS NOT NULL AND to_regclass('snapshots') IS NOT NULL",
    )
    .fetch_one(pg)
    .await
}
