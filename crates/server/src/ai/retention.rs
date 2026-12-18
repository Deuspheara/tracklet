//! How long what agents did is kept. The privacy page says these periods.
//!
//! Owns: `forget`. Writes: `ai_messages`, `ai_runs`, `ai_tool_calls`, `ai_approvals`.
use sqlx::PgPool;

/// A run's messages, what was asked and its final answer.
const EXCHANGES_KEPT_DAYS: i32 = 90;
/// The log of actions: what each was given and returned, and its approvals.
const ACTIONS_KEPT_DAYS: i32 = 365;
/// Rows per statement, so that a large backlog holds no lock for long.
const BATCH: u32 = 1000;
/// What a reader gets in place of a request that was deleted.
const GONE: &str = "Deleted after 90 days";

/// `words` as a reader gets them: a request past its period is stored empty.
pub(super) fn or_gone(words: String) -> String {
    match words.is_empty() {
        true => GONE.to_string(),
        false => words,
    }
}

/// Runs `change` on the rows of `table` that `rows` finds, a batch at a time, until none is left.
async fn in_batches(pg: &PgPool, change: &str, rows: &str, days: &[i32]) -> sqlx::Result<()> {
    let sql = format!("{change} WHERE ctid = ANY(ARRAY({rows} LIMIT {BATCH}))");
    loop {
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.clone()));
        for d in days {
            query = query.bind(*d);
        }
        if query.execute(pg).await?.rows_affected() == 0 {
            return Ok(());
        }
    }
}

/// SQL: the chat of the run `run` had nothing new asked in the last `days` (a bind). What a
/// chat still in use holds stays: its next turn reads what was said and done before.
fn quiet(run: &str, days: &str) -> String {
    format!(
        "NOT EXISTS (
            SELECT 1 FROM ai_runs r
            JOIN ai_runs later ON coalesce(later.chat, later.id) = coalesce(r.chat, r.id)
            WHERE r.id = {run} AND later.created_at >= now() - make_interval(days => {days}))"
    )
}

pub(super) async fn forget(pg: &PgPool) -> sqlx::Result<()> {
    let exchanges = [EXCHANGES_KEPT_DAYS];
    let actions = [ACTIONS_KEPT_DAYS, EXCHANGES_KEPT_DAYS];
    let messages = format!(
        "SELECT m.ctid FROM ai_messages m
         WHERE m.created_at < now() - make_interval(days => $1) AND {}",
        quiet("m.run_id", "$1")
    );
    in_batches(pg, "DELETE FROM ai_messages", &messages, &exchanges).await?;
    // The run stays, for what it cost and what it did. One still unfinished by then is stuck.
    let runs = format!(
        "SELECT u.ctid FROM ai_runs u WHERE u.created_at < now() - make_interval(days => $1)
           AND (u.prompt <> '' OR u.summary IS NOT NULL OR u.recap IS NOT NULL
                OR u.live IS NOT NULL) AND {}",
        quiet("u.id", "$1")
    );
    let emptied = "UPDATE ai_runs SET prompt = '', summary = NULL, recap = NULL, live = NULL";
    in_batches(pg, emptied, &runs, &exchanges).await?;
    // What a run reports about itself is part of its answer. Only the input holds its words, and
    // the preview is what keeps this read out of the list of actions.
    let reports = format!(
        "SELECT c.ctid FROM ai_tool_calls c WHERE c.tool = 'report'
           AND c.created_at < now() - make_interval(days => $1) AND c.input <> '{{}}'::jsonb
           AND {}",
        quiet("c.run_id", "$1")
    );
    let cleared = "UPDATE ai_tool_calls SET input = '{}', input_hash = ''";
    in_batches(pg, cleared, &reports, &exchanges).await?;
    let old_call = format!(
        "c.created_at < now() - make_interval(days => $1) AND {}",
        quiet("c.run_id", "$2")
    );
    // A call that signs a change still in a history stays, and so does the approval of a batch
    // that let such a call, or a recent one, through.
    let past = format!(
        "SELECT c.ctid FROM ai_tool_calls c WHERE {old_call}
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
    in_batches(pg, "DELETE FROM ai_tool_calls", &past, &actions).await?;
    // What is left of those keeps only who did what, and who approved it.
    let approvals = format!(
        "SELECT p.ctid FROM ai_approvals p JOIN ai_tool_calls c ON c.id = p.call_id
         WHERE {old_call} AND (p.why <> '' OR p.preview <> '{{}}'::jsonb)"
    );
    let cleared = "UPDATE ai_approvals SET why = '', preview = '{}'";
    in_batches(pg, cleared, &approvals, &actions).await?;
    let calls = format!(
        "SELECT c.ctid FROM ai_tool_calls c WHERE {old_call}
           AND (c.input <> '{{}}'::jsonb OR c.preview IS NOT NULL OR c.result IS NOT NULL
                OR c.undo IS NOT NULL OR c.problem IS NOT NULL)"
    );
    let emptied = "UPDATE ai_tool_calls SET input = '{}', input_hash = '', model_ref = NULL,
         preview = NULL, result = NULL, undo = NULL, problem = NULL";
    in_batches(pg, emptied, &calls, &actions).await
}
