//! The AI layer: the tools an agent may use,
//! the one pipeline every call goes through (preview, gate, approval, execution, audit, undo),
//! agent runs, and the endpoints for people and for MCP.
//!
//! Owns: `registry`, `routes`, `public_routes`, `prune`. Tables: `ai_settings`, `ai_runs`,
//! `ai_messages`, `ai_tool_calls`, `ai_approvals`, `ai_grants`, `ai_writes`, `ai_gate_locks`.
//! Parts: `calls` (the pipeline), `link` and `read` (tools), `access` (who reaches pull
//! requests), `settings` (a workspace's rules), `limits` (what can be limited), `budget` (what
//! a run used), `spend` (prices), `model` (the Claude API), `runs`, `api`, `privacy` (what of
//! others' actions a person is shown).
//! Not allowed: a write that skips the gate; the gate's rules (`tools`); workflows (the
//! worker's).
pub mod access;
mod api;
mod budget;
pub mod calls;
pub mod limits;
mod link;
pub mod model;
mod privacy;
mod read;
pub mod runs;
pub mod settings;
mod spend;

use crate::state::AppState;
use axum::Router;
use std::sync::Arc;
use tools::Registry;

/// What a run says is deleted after this long; the log of what was done stays.
const MESSAGES_KEPT_DAYS: i32 = 90;

/// Every tool there is.
pub fn registry(st: &AppState) -> Registry {
    Registry::default()
        .with(Arc::new(read::GetIssue::new(st)))
        .with(Arc::new(read::GetPullRequest::new(st)))
        .with(Arc::new(link::LinkPullRequest::new(st)))
}

/// People's endpoints (the old API's shape, like the other settings).
pub fn routes() -> Router<AppState> {
    api::routes()
}

/// What agents with an API key call: the MCP server's way in.
pub fn public_routes() -> Router<AppState> {
    api::public_routes()
}

/// Close approvals nobody decided in time, and forget old messages.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    calls::expire(pg).await?;
    sqlx::query!(
        "DELETE FROM ai_messages WHERE created_at < now() - make_interval(days => $1)",
        MESSAGES_KEPT_DAYS
    )
    .execute(pg)
    .await?;
    Ok(())
}
