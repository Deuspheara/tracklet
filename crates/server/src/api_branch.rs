//! The branch someone works on for an issue (`IssueWorkspace`, TRK-208): set and cleared over the
//! public API (MCP `set_issue_branch`), and shown with its chip (`model::workspace_chip`) wherever
//! the issue is read.
//!
//! Owns: `routes`, `branches_json`. Entry point: `routes` (merged by `lib.rs`).
//! Not allowed: keeping a local path: a body that names one is refused (TRK-208).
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
        "/api/v1/issues/{id}/branch",
        put(set_branch).delete(clear_branch),
    )
}

/// The words of `WORKSPACE_*`.
const STATUSES: [(&str, i64); 3] = [
    ("uncommitted", WORKSPACE_UNCOMMITTED),
    ("committed", WORKSPACE_COMMITTED),
    ("pushed", WORKSPACE_PUSHED),
];

fn status_word(status: i64) -> &'static str {
    STATUSES
        .iter()
        .find(|(_, n)| *n == status)
        .map_or("uncommitted", |(w, _)| w)
}

/// The branches worked on for `issue`, oldest first, each with its chip: the newest pull or merge
/// request of the branch linked to the issue decides it, else what its person said.
pub(crate) fn branches_json(v: &View, issue: Uuid) -> Vec<J> {
    let links: Vec<&Row> = v
        .of(ModelKind::GitLink)
        .chain(v.of(ModelKind::ExternalLink))
        .filter(|l| l.id_field("issue_id") == Some(issue))
        .collect();
    let mut rows: Vec<&Row> = v
        .of(ModelKind::IssueWorkspace)
        .filter(|w| w.id_field("issue_id") == Some(issue))
        .collect();
    rows.sort_by_key(|w| (w.int("created_at"), w.id));
    rows.into_iter()
        .map(|w| {
            let (chip, link) = workspace_chip(w, &links);
            let by = w.id_field("user_id");
            let person = by.and_then(|u| v.get(ModelKind::User, u));
            json!({
                "branch": w.str("branch"),
                "repository": w.str("repo"),
                "status": status_word(w.int("status")),
                "chip": chip.code(),
                "chip_label": chip.label(),
                "link_url": link.map(|l| l.str("url")),
                "by": {
                    "id": by,
                    "name": person.map(|p| p.str("name")),
                    "is_agent": person.is_some_and(|p| p.int("kind") == USER_AGENT),
                },
                "updated_at": w.int("updated_at"),
            })
        })
        .collect()
}

/// Where one works on an issue. No local path: one sent is refused, never kept.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchBody {
    /// The workspace; a token kept to one workspace may leave it out.
    pub workspace: Option<Uuid>,
    /// The branch name, as git writes it (`feature/feedback-api`).
    pub branch: String,
    /// `owner/repository` or `group/project`, when the branch name alone could match another
    /// repository's pull requests.
    pub repository: Option<String>,
    /// `uncommitted`, `committed` (not pushed) or `pushed`. Left out: as it was, or `uncommitted`.
    pub status: Option<String>,
}

#[utoipa::path(
    put, path = "/api/v1/issues/{id}/branch", operation_id = "setIssueBranch", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = BranchBody,
    responses((status = 200, description = "The issue's `branches`, each `{branch, repository, status, chip, chip_label, link_url, by: {id, name, is_agent}, updated_at}`. `chip` is `uncommitted`, `committed`, `pushed`, `pr_open`, `mr_open`, `pr_draft`, `mr_draft`, `merged` or `closed`: a linked pull or merge request of the branch decides it, else `status`.", body = Object),
        (status = 400, description = "A missing workspace, a branch name git would refuse, or an unknown status.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema (a local path is refused), or the change was refused.", body = ErrorBody))
)]
async fn set_branch(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<BranchBody>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let branch = b.branch.trim().to_string();
    if !is_branch_name(&branch) {
        return Err(ApiError::bad("`branch` is not a branch name git accepts"));
    }
    let repo = b.repository.unwrap_or_default().trim().to_string();
    if repo.chars().count() > MAX_GIT_REPO || repo.contains(char::is_whitespace) {
        return Err(ApiError::bad("`repository` is not a repository name"));
    }
    let row_id = issue_workspace_id(issue.id, ctx.user_id);
    let old = v.get(ModelKind::IssueWorkspace, row_id);
    let status = match b.status.as_deref().map(str::trim) {
        Some(word) => STATUSES
            .iter()
            .find(|(w, _)| w.eq_ignore_ascii_case(word))
            .map(|(_, n)| *n)
            .ok_or_else(|| ApiError::bad("`status` is uncommitted, committed or pushed"))?,
        None => old.map_or(WORKSPACE_UNCOMMITTED, |o| o.int("status")),
    };
    let now = st.engine.clock.now_ms();
    let row = IssueWorkspace {
        id: row_id,
        team_id: issue.id_field("team_id").unwrap_or_default(),
        issue_id: issue.id,
        user_id: ctx.user_id,
        branch,
        repo,
        status,
        created_at: old.map_or(now, |o| o.int("created_at")),
        updated_at: now,
    };
    let mut fields = row.to_fields();
    let op = match old {
        None => Op::Insert {
            model: ModelKind::IssueWorkspace,
            id: row_id,
            fields,
        },
        Some(o) => {
            fields.retain(|k, val| o.fields.get(k) != Some(val) || k == "updated_at");
            Op::Update {
                model: ModelKind::IssueWorkspace,
                id: row_id,
                fields,
            }
        }
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &a, ctx.workspace_id, issue.id).await
}

#[utoipa::path(
    delete, path = "/api/v1/issues/{id}/branch", operation_id = "clearIssueBranch", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), Ws),
    responses((status = 200, description = "The issue's remaining `branches`, as `setIssueBranch` answers them.", body = Object),
        (status = 400, description = "A missing workspace.", body = ErrorBody),
        (status = 404, description = "No such issue, or no branch of yours on it.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn clear_branch(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let row_id = issue_workspace_id(issue.id, ctx.user_id);
    if v.get(ModelKind::IssueWorkspace, row_id).is_none() {
        return Err(ApiError::not_found("no branch of yours on this issue"));
    }
    let op = Op::Delete {
        model: ModelKind::IssueWorkspace,
        id: row_id,
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &a, ctx.workspace_id, issue.id).await
}

/// The issue's branches as they are after a change.
async fn reply(st: &AppState, a: &Authed, ws: Uuid, issue: Uuid) -> ApiResult<Json<J>> {
    let (_, v) = context(st, a, Some(ws)).await?;
    Ok(Json(json!({ "branches": branches_json(&v, issue) })))
}
