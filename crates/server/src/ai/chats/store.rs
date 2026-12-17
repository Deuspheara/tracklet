//! The queries behind a person's chats.
//!
//! Owns: the SQL of `chats` (`ai_runs`, `ai_tool_calls`, `ai_approvals`, `ai_messages`, read
//! only). Not allowed: routes, or anyone's chats but the given account's.
use serde_json::Value as J;
use sqlx::PgPool;
use uuid::Uuid;

pub(super) struct Chat {
    pub(super) id: Uuid,
    pub(super) title: String,
    pub(super) status: String,
    pub(super) used: i64,
}

/// The chats of `account` in `ws`, the one last used first.
pub(super) async fn chats(
    pg: &PgPool,
    ws: Uuid,
    account: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<Chat>> {
    sqlx::query_as!(
        Chat,
        r#"SELECT coalesce(chat, id) AS "id!",
                  (array_agg(prompt ORDER BY prompt = '', created_at, id))[1] AS "title!",
                  (array_agg(status ORDER BY created_at DESC, id DESC))[1] AS "status!",
                  (extract(epoch FROM max(created_at)) * 1000)::bigint AS "used!"
           FROM ai_runs WHERE workspace_id = $1 AND created_by = $2
           GROUP BY coalesce(chat, id) ORDER BY max(created_at) DESC LIMIT $3"#,
        ws,
        account,
        limit
    )
    .fetch_all(pg)
    .await
}

/// One run of a chat.
pub(super) struct Turn {
    pub(super) id: Uuid,
    pub(super) prompt: String,
    pub(super) status: String,
    pub(super) problem: Option<String>,
    pub(super) stopped_by: Option<String>,
    pub(super) live: Option<J>,
    pub(super) cost_micro_usd: i64,
    pub(super) created: i64,
}

/// The runs of `chat`, oldest first; none when it is not `account`'s.
pub(super) async fn turns(
    pg: &PgPool,
    ws: Uuid,
    account: Uuid,
    chat: Uuid,
) -> sqlx::Result<Vec<Turn>> {
    sqlx::query_as!(
        Turn,
        r#"SELECT id, prompt, status, problem, stopped_by, live, cost_micro_usd,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!"
           FROM ai_runs
           WHERE coalesce(chat, id) = $1 AND workspace_id = $2 AND created_by = $3
           ORDER BY created_at, id"#,
        chat,
        ws,
        account
    )
    .fetch_all(pg)
    .await
}

/// A tool call of a run, with the approval it waits for.
pub(super) struct Call {
    pub(super) id: Uuid,
    pub(super) status: String,
    pub(super) preview: Option<J>,
    pub(super) problem: Option<String>,
    pub(super) result: Option<J>,
    pub(super) run_id: Option<Uuid>,
    pub(super) tool: String,
    pub(super) undoable: bool,
    pub(super) approval: Option<Uuid>,
    pub(super) why: Option<String>,
    pub(super) asked: Option<i64>,
    pub(super) expires: Option<i64>,
}

pub(super) async fn calls(pg: &PgPool, runs: &[Uuid]) -> sqlx::Result<Vec<Call>> {
    sqlx::query_as!(
        Call,
        r#"SELECT c.id, c.status, c.preview, c.problem, c.result, c.run_id, c.tool,
                  c.undo IS NOT NULL AS "undoable!",
                  p.id AS "approval?", p.why AS "why?",
                  (extract(epoch FROM p.created_at) * 1000)::bigint AS "asked?",
                  (extract(epoch FROM p.expires_at) * 1000)::bigint AS "expires?"
           FROM ai_tool_calls c
           LEFT JOIN ai_approvals p ON p.call_id = c.id AND p.status = 'pending'
           WHERE c.run_id = ANY($1)"#,
        runs
    )
    .fetch_all(pg)
    .await
}

/// What the model wrote in one turn of a run.
pub(super) struct Reply {
    pub(super) run_id: Uuid,
    pub(super) content: J,
}

pub(super) async fn replies(pg: &PgPool, runs: &[Uuid]) -> sqlx::Result<Vec<Reply>> {
    sqlx::query_as!(
        Reply,
        "SELECT run_id, content FROM ai_messages
         WHERE run_id = ANY($1) AND role = 'assistant' ORDER BY run_id, seq",
        runs
    )
    .fetch_all(pg)
    .await
}
