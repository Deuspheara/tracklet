//! What a turn of the model adds to its run.
//!
//! Owns: nothing. Writes: `ai_runs`.
use super::spend::Spent;
use uuid::Uuid;

/// Count the turn in its run; `true` when the run was stopped while the model was answering: the
/// turn is kept and charged, and nothing else is done.
pub(super) async fn turn(
    tx: &mut sqlx::PgConnection,
    run: Uuid,
    spent: &Spent,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"UPDATE ai_runs
         SET status = CASE WHEN finished_at IS NULL THEN 'running' ELSE status END,
             turns = turns + 1, live = NULL,
             input_tokens = input_tokens + $2, output_tokens = output_tokens + $3,
             cost_micro_usd = cost_micro_usd + $4
         WHERE id = $1
         RETURNING finished_at IS NOT NULL AS "ended!""#,
        run,
        spent.input_tokens,
        spent.output_tokens,
        spent.micro_usd
    )
    .fetch_one(tx)
    .await
}
