//! The queries behind imports started from the apps.
//!
//! Owns: the SQL of `runs` (`import_runs`). Not allowed: routes, or taking a credential.
use sqlx::PgPool;
use uuid::Uuid;

/// Mark as failed the runs still running after `minutes`.
pub(super) async fn fail_stale(pg: &PgPool, minutes: i32) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE import_runs SET state = 'failed', finished_at = now(),
             report = report || ARRAY['The server stopped before the import finished: start it again.']
         WHERE state = 'running' AND created_at < now() - make_interval(mins => $1)",
        minutes
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Imports running on the server, and those `account` started in the last hour.
pub(super) async fn load(pg: &PgPool, account: Uuid) -> sqlx::Result<(i64, i64)> {
    let busy = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE state = 'running') AS "running!",
                  count(*) FILTER (WHERE started_by = $1
                                   AND created_at > now() - interval '1 hour') AS "mine!"
           FROM import_runs"#,
        account
    )
    .fetch_one(pg)
    .await?;
    Ok((busy.running, busy.mine))
}

pub(super) struct New<'a> {
    pub(super) id: Uuid,
    pub(super) workspace: Uuid,
    pub(super) by: Uuid,
    pub(super) source: &'a str,
    pub(super) project: &'a str,
}

/// False when the workspace already has a run going.
pub(super) async fn start(pg: &PgPool, new: New<'_>) -> sqlx::Result<bool> {
    let made = sqlx::query!(
        "INSERT INTO import_runs (id, workspace_id, started_by, source, project)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
        new.id,
        new.workspace,
        new.by,
        new.source,
        new.project
    )
    .execute(pg)
    .await?;
    Ok(made.rows_affected() > 0)
}

/// Record how a run ended.
pub(super) async fn finish(
    pg: &PgPool,
    id: Uuid,
    state: &str,
    issues: i32,
    report: &[String],
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE import_runs SET state = $2, issues = $3, report = $4, finished_at = now()
             WHERE id = $1",
        id,
        state,
        issues,
        report
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) struct Run {
    pub(super) id: Uuid,
    pub(super) source: String,
    pub(super) project: String,
    pub(super) state: String,
    pub(super) issues: i32,
    pub(super) report: Vec<String>,
    pub(super) created: i64,
    pub(super) finished: Option<i64>,
}

/// The latest runs of `ws`.
pub(super) async fn latest(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Run>> {
    sqlx::query_as!(
        Run,
        r#"SELECT id, source, project, state, issues, report,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM finished_at) * 1000)::bigint AS "finished?"
           FROM import_runs WHERE workspace_id = $1 ORDER BY created_at DESC LIMIT 20"#,
        ws
    )
    .fetch_all(pg)
    .await
}

pub(super) async fn one(pg: &PgPool, ws: Uuid, id: Uuid) -> sqlx::Result<Option<Run>> {
    sqlx::query_as!(
        Run,
        r#"SELECT id, source, project, state, issues, report,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM finished_at) * 1000)::bigint AS "finished?"
           FROM import_runs WHERE workspace_id = $1 AND id = $2"#,
        ws,
        id
    )
    .fetch_optional(pg)
    .await
}
