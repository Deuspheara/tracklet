//! Where a person or agent stands on an issue, with the proof of it (`IssueCheckpoint`,
//! TRK-445): written and cleared over the public API (MCP `set_issue_checkpoint`), and read with
//! the issue, so another session can take the work up without doing it again.
//!
//! Owns: `routes`, `checkpoints_json`. Entry point: `routes` (merged by `lib.rs`).
//! Not allowed: checking or loading what a proof says: it is what its author declares.
//! Depends on: `api` (view, writes), the same pipeline and permissions.
use crate::api::{View, Ws, resolve_issue, run};
use crate::api_doc::ErrorBody;
use crate::api_planning::context;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::put,
};
use model::*;
use protocol::Op;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::ToSchema;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/issues/{id}/checkpoint",
        put(set_checkpoint).delete(clear_checkpoint),
    )
}

/// The checkpoints of `issue`, latest first.
pub(crate) fn checkpoints_json(v: &View, issue: Uuid) -> Vec<J> {
    let mut rows: Vec<&Row> = v
        .of(ModelKind::IssueCheckpoint)
        .filter(|c| c.id_field("issue_id") == Some(issue))
        .collect();
    rows.sort_by_key(|c| (std::cmp::Reverse(c.int("updated_at")), c.id));
    rows.into_iter()
        .map(|c| {
            let by = c.id_field("user_id");
            let person = by.and_then(|u| v.get(ModelKind::User, u));
            json!({
                "step": c.str("step"),
                "next": c.str("next"),
                "tests": c.str("tests"),
                "not_verified": c.str("not_verified"),
                "pr_url": c.str("pr_url"),
                "capture_url": c.str("capture_url"),
                "by": {
                    "id": by,
                    "name": person.map(|p| p.str("name")),
                    "is_agent": person.is_some_and(|p| p.int("kind") == USER_AGENT),
                },
                "updated_at": c.int("updated_at"),
            })
        })
        .collect()
}

/// A checkpoint. A field left out stays as it was; an empty one is cleared.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckpointBody {
    /// The workspace; a token kept to one workspace may leave it out.
    pub workspace: Option<Uuid>,
    /// The step the work stands at, at most 500 characters. Required the first time.
    pub step: Option<String>,
    /// What is left to do.
    pub next: Option<String>,
    /// What was run, and how it went.
    pub tests: Option<String>,
    /// What was not verified.
    pub not_verified: Option<String>,
    /// The pull or merge request, an `https` address.
    pub pr_url: Option<String>,
    /// A screenshot, an `https` address.
    pub capture_url: Option<String>,
}

#[utoipa::path(
    put, path = "/api/v1/issues/{id}/checkpoint", operation_id = "setIssueCheckpoint", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = CheckpointBody,
    responses((status = 200, description = "The issue's `checkpoints`, latest first, each `{step, next, tests, not_verified, pr_url, capture_url, by: {id, name, is_agent}, updated_at}`. An empty string means none was given.", body = Object),
        (status = 400, description = "A missing workspace, or no `step` on a first checkpoint.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, a text is too long, a link is not `https`, or the change was refused.", body = ErrorBody))
)]
async fn set_checkpoint(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<CheckpointBody>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let row_id = issue_checkpoint_id(issue.id, ctx.user_id);
    let old = v.get(ModelKind::IssueCheckpoint, row_id);
    if old.is_none() && b.step.is_none() {
        return Err(ApiError::bad("`step` is required the first time"));
    }
    let text = |given: Option<String>, field: &str| match given {
        Some(t) => t.trim().to_string(),
        None => old.map_or_else(String::new, |o| o.str(field).to_string()),
    };
    let now = st.engine.clock.now_ms();
    let row = IssueCheckpoint {
        id: row_id,
        team_id: issue.id_field("team_id").unwrap_or_default(),
        issue_id: issue.id,
        user_id: ctx.user_id,
        step: text(b.step, "step"),
        next: text(b.next, "next"),
        tests: text(b.tests, "tests"),
        not_verified: text(b.not_verified, "not_verified"),
        pr_url: text(b.pr_url, "pr_url"),
        capture_url: text(b.capture_url, "capture_url"),
        created_at: old.map_or(now, |o| o.int("created_at")),
        updated_at: now,
    };
    let mut fields = row.to_fields();
    let op = match old {
        None => Op::Insert {
            model: ModelKind::IssueCheckpoint,
            id: row_id,
            fields,
        },
        Some(o) => {
            fields.retain(|k, val| o.fields.get(k) != Some(val) || k == "updated_at");
            Op::Update {
                model: ModelKind::IssueCheckpoint,
                id: row_id,
                fields,
            }
        }
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &a, ctx.workspace_id, issue.id).await
}

#[utoipa::path(
    delete, path = "/api/v1/issues/{id}/checkpoint", operation_id = "clearIssueCheckpoint", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), Ws),
    responses((status = 200, description = "The issue's remaining `checkpoints`, as `setIssueCheckpoint` answers them.", body = Object),
        (status = 400, description = "A missing workspace.", body = ErrorBody),
        (status = 404, description = "No such issue, or no checkpoint of yours on it.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn clear_checkpoint(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let row_id = issue_checkpoint_id(issue.id, ctx.user_id);
    if v.get(ModelKind::IssueCheckpoint, row_id).is_none() {
        return Err(ApiError::not_found("no checkpoint of yours on this issue"));
    }
    let op = Op::Delete {
        model: ModelKind::IssueCheckpoint,
        id: row_id,
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &a, ctx.workspace_id, issue.id).await
}

/// The issue's checkpoints as they are after a change.
async fn reply(st: &AppState, a: &Authed, ws: Uuid, issue: Uuid) -> ApiResult<Json<J>> {
    let (_, v) = context(st, a, Some(ws)).await?;
    Ok(Json(json!({ "checkpoints": checkpoints_json(&v, issue) })))
}
