//! The queries behind the AI endpoints.
//!
//! Owns: the SQL of `api` (`ai_approvals`, `ai_tool_calls`, `ai_runs`, `ai_messages`, read only).
//! Not allowed: routes, or deciding who may see a row.
use serde_json::Value as J;
use sqlx::PgPool;
use uuid::Uuid;

/// Whose rows a list holds: everyone's for an admin, else the caller's.
#[derive(Clone, Copy)]
pub(super) struct Reader {
    pub(super) workspace: Uuid,
    pub(super) account: Uuid,
    pub(super) admin: bool,
}

pub(super) struct Approval {
    pub(super) id: Uuid,
    pub(super) why: String,
    pub(super) preview: J,
    pub(super) input: J,
    pub(super) tool: String,
    pub(super) run_id: Option<Uuid>,
    pub(super) requested_for: Uuid,
    pub(super) requested_name: Option<String>,
    pub(super) created: i64,
    pub(super) expires: i64,
}

/// The approvals waiting, oldest first.
pub(super) async fn pending_approvals(
    pg: &PgPool,
    r: Reader,
    limit: i64,
) -> sqlx::Result<Vec<Approval>> {
    sqlx::query_as!(
        Approval,
        r#"SELECT p.id, p.why, p.preview, c.input, c.tool, c.run_id, p.requested_for,
                  b.name AS "requested_name?",
                  (extract(epoch FROM p.created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM p.expires_at) * 1000)::bigint AS "expires!"
           FROM ai_approvals p
           JOIN ai_tool_calls c ON c.id = p.call_id
           LEFT JOIN accounts b ON b.id = p.requested_for
           WHERE p.workspace_id = $1 AND p.status = 'pending' AND ($2 OR p.requested_for = $3)
             AND p.expires_at > now()
           ORDER BY p.created_at LIMIT $4"#,
        r.workspace,
        r.admin,
        r.account,
        limit
    )
    .fetch_all(pg)
    .await
}

pub(super) struct Call {
    pub(super) id: Uuid,
    pub(super) tool: String,
    pub(super) status: String,
    pub(super) preview: Option<J>,
    pub(super) problem: Option<String>,
    pub(super) run_id: Option<Uuid>,
    pub(super) on_behalf_of: Uuid,
    pub(super) undoable: bool,
    pub(super) behalf_name: Option<String>,
    pub(super) created: i64,
}

/// The latest changes agents made or asked to make.
pub(super) async fn latest_calls(pg: &PgPool, r: Reader, limit: i64) -> sqlx::Result<Vec<Call>> {
    sqlx::query_as!(
        Call,
        r#"SELECT c.id, c.tool, c.status, c.preview, c.problem, c.run_id, c.on_behalf_of,
                  c.undo IS NOT NULL AS "undoable!", b.name AS "behalf_name?",
                  (extract(epoch FROM c.created_at) * 1000)::bigint AS "created!"
           FROM ai_tool_calls c LEFT JOIN accounts b ON b.id = c.on_behalf_of
           WHERE c.workspace_id = $1 AND ($2 OR c.on_behalf_of = $3)
             -- Reading is logged but not listed.
             AND coalesce(c.preview->>'effect', '') <> 'read'
           ORDER BY c.created_at DESC LIMIT $4"#,
        r.workspace,
        r.admin,
        r.account,
        limit
    )
    .fetch_all(pg)
    .await
}

pub(super) struct Started {
    pub(super) id: Uuid,
    pub(super) prompt: String,
    pub(super) status: String,
    pub(super) summary: Option<String>,
    pub(super) problem: Option<String>,
    pub(super) created_by: Uuid,
    pub(super) stopped_by: Option<String>,
    pub(super) cost_micro_usd: i64,
    pub(super) created: i64,
}

pub(super) async fn latest_runs(pg: &PgPool, r: Reader, limit: i64) -> sqlx::Result<Vec<Started>> {
    sqlx::query_as!(
        Started,
        r#"SELECT id, prompt, status, summary, problem, created_by, stopped_by, cost_micro_usd,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!"
           FROM ai_runs WHERE workspace_id = $1 AND ($2 OR created_by = $3)
           ORDER BY created_at DESC LIMIT $4"#,
        r.workspace,
        r.admin,
        r.account,
        limit
    )
    .fetch_all(pg)
    .await
}

/// Whether the reader has a run `id`.
pub(super) async fn has_run(pg: &PgPool, r: Reader, id: Uuid) -> sqlx::Result<bool> {
    let found = sqlx::query_scalar!(
        "SELECT id FROM ai_runs WHERE id = $1 AND workspace_id = $2
             AND ($3 OR created_by = $4)",
        id,
        r.workspace,
        r.admin,
        r.account
    )
    .fetch_optional(pg)
    .await?;
    Ok(found.is_some())
}

pub(super) struct Run {
    pub(super) prompt: String,
    pub(super) status: String,
    pub(super) summary: Option<String>,
    pub(super) problem: Option<String>,
    pub(super) model: Option<String>,
    pub(super) turns: i32,
    pub(super) input_tokens: i64,
    pub(super) output_tokens: i64,
    pub(super) created_by: Uuid,
    pub(super) stopped_by: Option<String>,
}

pub(super) async fn run(pg: &PgPool, id: Uuid) -> sqlx::Result<Run> {
    sqlx::query_as!(
        Run,
        r#"SELECT prompt, status, summary, problem, model, turns, input_tokens, output_tokens,
                  created_by, stopped_by
           FROM ai_runs WHERE id = $1"#,
        id
    )
    .fetch_one(pg)
    .await
}

pub(super) struct Message {
    pub(super) role: String,
    pub(super) content: J,
    pub(super) model: Option<String>,
}

pub(super) async fn messages(pg: &PgPool, run: Uuid) -> sqlx::Result<Vec<Message>> {
    sqlx::query_as!(
        Message,
        "SELECT role, content, model FROM ai_messages WHERE run_id = $1 ORDER BY seq",
        run
    )
    .fetch_all(pg)
    .await
}

pub(super) async fn slug(pg: &PgPool, ws: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT slug FROM workspaces_index WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(pg)
    .await
}

/// Whether `account` made the call `id` of `ws` with a key, outside any run.
pub(super) async fn has_keyed_call(
    pg: &PgPool,
    ws: Uuid,
    account: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    let found = sqlx::query_scalar!(
        "SELECT id FROM ai_tool_calls
         WHERE id = $1 AND workspace_id = $2 AND on_behalf_of = $3 AND run_id IS NULL",
        id,
        ws,
        account
    )
    .fetch_optional(pg)
    .await?;
    Ok(found.is_some())
}
