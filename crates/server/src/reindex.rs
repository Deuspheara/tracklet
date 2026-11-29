//! Start-up maintenance, each task once per database: rebuild the secondary index
//! (`sync_server/src/engine/reindex.rs`) and give existing issues their activity row
//! (`engine/activity.rs`). Runs after migrations and before the server listens.
//! Owns: `run_once`. Entry points: `main`.
use crate::state::AppState;
use sqlx::PgConnection;
use sync_server::Store;

const TASK: &str = "reindex-entity-refs-1";
const ACTIVITY: &str = "issue-activity-1";
/// Advisory lock id so that replicas starting together do the work once.
const LOCK: i64 = 0x7472_6163_6b6c;

/// Run the tasks this database has not had yet.
pub async fn run_once(st: &AppState) -> anyhow::Result<()> {
    // A transaction-scoped lock: released on commit, or if the process dies.
    let mut guard = st.pg.begin().await?;
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", LOCK)
        .execute(&mut *guard)
        .await?;
    if !done(&mut guard, TASK).await? {
        let mut rows = 0;
        for ws in st.store.list_workspaces().await? {
            rows += st.engine.reindex(ws).await?;
        }
        tracing::info!(rows, "rebuilt the secondary index");
        mark(&mut guard, TASK).await?;
    }
    if !done(&mut guard, ACTIVITY).await? {
        let mut rows = 0;
        for ws in st.store.list_workspaces().await? {
            rows += st.engine.backfill_activity(ws).await?;
        }
        tracing::info!(rows, "recorded when each issue last changed");
        mark(&mut guard, ACTIVITY).await?;
    }
    guard.commit().await?;
    Ok(())
}

async fn done(guard: &mut PgConnection, task: &str) -> sqlx::Result<bool> {
    let row = sqlx::query!("SELECT task FROM maintenance_done WHERE task = $1", task)
        .fetch_optional(guard)
        .await?;
    Ok(row.is_some())
}

async fn mark(guard: &mut PgConnection, task: &str) -> sqlx::Result<()> {
    sqlx::query!("INSERT INTO maintenance_done (task) VALUES ($1)", task)
        .execute(guard)
        .await?;
    Ok(())
}
