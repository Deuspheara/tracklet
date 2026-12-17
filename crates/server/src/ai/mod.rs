//! The AI layer: the tools an agent may use,
//! the one pipeline every call goes through (preview, gate, approval, execution, audit, undo),
//! agent runs, and the endpoints for people and for MCP.
//!
//! Owns: `registry`, `routes`, `public_routes`, `prune`. Tables: `ai_settings`, `ai_runs`,
//! `ai_messages`, `ai_tool_calls`, `ai_approvals`, `ai_grants`, `ai_writes`, `ai_gate_locks`.
//! Parts: `calls` (the pipeline), `link`, `read`, `recap` and `workspace` (tools), `access` (who reaches pull
//! requests), `by_event` (runs that may remove nothing), `settings` (a workspace's rules),
//! `limits` (what can be limited), `budget` (what a run used), `spend` (prices), `model` and
//! `stream` (the Claude API), `runs`, `chats` (a conversation as the app shows it), `api`,
//! `security` (what was stopped, counted), `privacy` (what of
//! others' actions a person is shown).
//! Not allowed: a write that skips the gate; the gate's rules (`tools`); workflows (the
//! worker's).
pub mod access;
pub(crate) mod api;
mod boards;
mod budget;
mod by_event;
pub mod calls;
mod chats;
pub(crate) mod diff;
pub mod limits;
mod link;
mod link_versions;
pub mod model;
mod privacy;
mod read;
mod recap;
mod record;
mod room;
pub mod runs;
pub mod security;
pub mod settings;
pub(crate) mod signature;
mod spend;
mod stream;
mod untrusted;
mod workspace;

use crate::state::AppState;
use axum::Router;
use std::sync::Arc;
use tools::Registry;

/// What a run says is deleted after this long; the log of what was done stays.
const MESSAGES_KEPT_DAYS: i32 = 90;

/// Every tool there is.
pub fn registry(st: &AppState) -> Registry {
    let own = Registry::default()
        .with(Arc::new(read::GetIssue::new(st)))
        .with(Arc::new(read::GetPullRequest::new(st)))
        .with(Arc::new(link::LinkPullRequest::new(st)))
        .with(Arc::new(recap::Report::new(st)));
    workspace::all(st).fold(own, Registry::with)
}

/// The tools an API key may call here; the tracker's others it calls over MCP or the API.
pub(crate) const KEYED: [&str; 3] = ["get_issue", "get_pull_request", "link_pr_to_issue"];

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
