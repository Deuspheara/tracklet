//! How many runs one account may have going at once.
//!
//! Owns: nothing. Reads: `ai_runs`.
use super::calls::CallError;
use crate::state::AppState;
use uuid::Uuid;

const MAX_ACTIVE_RUNS: i64 = 3;

/// The transaction a new run of `by` is made in. Where runs are paid for, an account has only a
/// few going at once: each may spend before any of them is counted.
pub(super) async fn begin(
    st: &AppState,
    by: Uuid,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, CallError> {
    let mut tx = st.pg.begin().await?;
    if st.cfg.billing.provider().is_none() {
        return Ok(tx);
    }
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('ai_runs:' || $1::text, 0))")
        .bind(by)
        .execute(&mut *tx)
        .await?;
    let going: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ai_runs WHERE created_by = $1 AND status IN ('queued', 'running')",
    )
    .bind(by)
    .fetch_one(&mut *tx)
    .await?;
    if going >= MAX_ACTIVE_RUNS {
        return Err(CallError::Conflict(
            "the agent is still busy with your other requests: wait, or stop one".into(),
        ));
    }
    Ok(tx)
}
