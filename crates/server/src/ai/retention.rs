//! How long what agents did is kept. The privacy page says these periods.
//!
//! Owns: `forget`. Writes: `ai_messages`, `ai_runs`, `ai_tool_calls`, `ai_approvals`.
use sqlx::PgPool;

/// A run's messages, what was asked and its final answer.
const EXCHANGES_KEPT_DAYS: i32 = 90;
/// The log of actions: what each was given and returned, and its approvals.
const ACTIONS_KEPT_DAYS: i32 = 365;

/// Actions past their period. Those of a chat still in use stay: what it read decides what its
/// next turn may do and who may read it.
const OLD_CALL: &str = "c.created_at < now() - make_interval(days => $1)
    AND NOT EXISTS (
        SELECT 1 FROM ai_runs r
        JOIN ai_runs later ON coalesce(later.chat, later.id) = coalesce(r.chat, r.id)
        WHERE r.id = c.run_id
          AND later.created_at >= now() - make_interval(days => $2))";

pub(super) async fn forget(pg: &PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM ai_messages WHERE created_at < now() - make_interval(days => $1)")
        .bind(EXCHANGES_KEPT_DAYS)
        .execute(pg)
        .await?;
    // The run stays, for what it cost and what it did. One still unfinished by then is stuck.
    sqlx::query(
        "UPDATE ai_runs SET prompt = '', summary = NULL, recap = NULL, live = NULL
         WHERE created_at < now() - make_interval(days => $1)
           AND (prompt <> '' OR summary IS NOT NULL OR recap IS NOT NULL OR live IS NOT NULL)",
    )
    .bind(EXCHANGES_KEPT_DAYS)
    .execute(pg)
    .await?;
    // What a run reports about itself is part of its answer. Only the input holds its words, and
    // the preview is what keeps this read out of the list of actions.
    sqlx::query(
        "UPDATE ai_tool_calls SET input = '{}', input_hash = ''
         WHERE tool = 'report' AND created_at < now() - make_interval(days => $1)
           AND input <> '{}'::jsonb",
    )
    .bind(EXCHANGES_KEPT_DAYS)
    .execute(pg)
    .await?;
    // A call that signs a change still in a history stays, and so does the approval of a batch
    // that let such a call, or a recent one, through.
    let delete = format!(
        "DELETE FROM ai_tool_calls c WHERE {OLD_CALL}
           AND NOT EXISTS (SELECT 1 FROM change_authors s
                           WHERE s.workspace_id = c.workspace_id AND s.call_id = c.id)
           AND NOT EXISTS (
               SELECT 1 FROM ai_approvals a
               JOIN ai_tool_calls other ON other.approval_id = a.id AND other.id <> c.id
               WHERE a.call_id = c.id
                 AND (other.created_at >= now() - make_interval(days => $1)
                      OR EXISTS (SELECT 1 FROM change_authors s
                                 WHERE s.workspace_id = other.workspace_id
                                   AND s.call_id = other.id)))"
    );
    // What is left of those keeps only who did what, and who approved it.
    let empty = format!(
        "UPDATE ai_tool_calls c SET input = '{{}}', input_hash = '', model_ref = NULL,
             preview = NULL, result = NULL, undo = NULL, problem = NULL
         WHERE {OLD_CALL}
           AND (c.input <> '{{}}'::jsonb OR c.preview IS NOT NULL OR c.result IS NOT NULL
                OR c.undo IS NOT NULL OR c.problem IS NOT NULL)"
    );
    let approvals = format!(
        "UPDATE ai_approvals p SET why = '', preview = '{{}}' FROM ai_tool_calls c
         WHERE p.call_id = c.id AND {OLD_CALL} AND (p.why <> '' OR p.preview <> '{{}}'::jsonb)"
    );
    for sql in [delete, approvals, empty] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(ACTIONS_KEPT_DAYS)
            .bind(EXCHANGES_KEPT_DAYS)
            .execute(pg)
            .await?;
    }
    Ok(())
}
