//! Reporting what someone wrote, and blocking people (TRK-283).
//!
//! A report keeps the text as it is then and is mailed to whoever runs the server (`reports`). A
//! block is the caller's own `UserBlock` row; what it hides is `blocked`'s matter.
//! Owns: `POST reports`, `GET blocks`, `PUT`/`DELETE blocks/{user_id}`. Depends on: `workspace`,
//! `reports` (storing). Not allowed: deciding what a block hides.
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{error::*, reports, state::AppState};
use axum::{Json, extract::Path, http::StatusCode};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// The longest note a reporter may add, in characters.
const MAX_NOTE: usize = 1_000;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(report))
        .routes(routes!(list_blocks))
        .routes(routes!(block, unblock))
}

#[derive(Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportReason {
    Abuse,
    Spam,
    Illegal,
    Other,
}

impl ReportReason {
    fn name(self) -> &'static str {
        match self {
            ReportReason::Abuse => "abuse",
            ReportReason::Spam => "spam",
            ReportReason::Illegal => "illegal",
            ReportReason::Other => "other",
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewReport {
    /// The issue reported, or the one the reported comment is on.
    pub issue_id: Uuid,
    /// The comment reported; without it the report is about the issue.
    pub comment_id: Option<Uuid>,
    pub reason: ReportReason,
    /// What the reporter wants to add, at most 1000 characters.
    pub note: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Reported {
    pub id: Uuid,
}

/// Report an issue or a comment to whoever runs the server.
#[utoipa::path(post, path = "/workspaces/{ws}/reports", operation_id = "reportContent",
    params(("ws" = Uuid, Path)),
    request_body = NewReport,
    responses((status = 201, body = Reported), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn report(
    mut ws: Workspace,
    Json(b): Json<NewReport>,
) -> ApiResult<(StatusCode, Json<Reported>)> {
    let note = b.note.as_deref().unwrap_or_default().trim().to_string();
    if note.chars().count() > MAX_NOTE {
        return Err(ApiError::bad("the note is too long"));
    }
    let id = ws.new_id();
    // As it is kept: someone blocked may still be reported.
    let issue = ws
        .stored(ModelKind::Issue, b.issue_id)
        .ok_or_else(|| ApiError::not_found("issue not found"))?;
    let (author, text) = match b.comment_id {
        Some(comment) => {
            let comment = ws
                .stored(ModelKind::Comment, comment)
                .filter(|c| c.id_field("issue_id") == Some(b.issue_id))
                .ok_or_else(|| ApiError::not_found("comment not found"))?;
            (comment.id_field("author_id"), plain(comment, "body"))
        }
        None => (
            issue.id_field("creator_id"),
            format!("{}\n\n{}", issue.str("title"), plain(issue, "description")),
        ),
    };
    let author = author.unwrap_or_default();
    if author == ws.user_id() {
        return Err(ApiError::bad("you wrote this yourself"));
    }
    let report = reports::Report {
        id,
        workspace: ws.id(),
        reporter: ws.user_id(),
        author,
        issue: b.issue_id,
        comment: b.comment_id,
        reason: b.reason.name(),
        note,
        snapshot: text,
    };
    reports::file(ws.state(), report).await?;
    Ok((StatusCode::CREATED, Json(Reported { id })))
}

fn plain(row: &Row, field: &str) -> String {
    match row.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b),
        _ => String::new(),
    }
}

#[derive(Serialize, ToSchema)]
pub struct Blocked {
    pub user_id: Uuid,
    pub name: String,
    pub blocked_at: i64,
}

/// The people you blocked in this workspace, newest first.
#[utoipa::path(get, path = "/workspaces/{ws}/blocks", operation_id = "listBlocks",
    params(("ws" = Uuid, Path)),
    responses((status = 200, body = Vec<Blocked>), (status = 401, body = ErrorBody)))]
async fn list_blocks(ws: Workspace) -> Json<Vec<Blocked>> {
    let mut blocked: Vec<Blocked> = ws
        .rows_of(ModelKind::UserBlock, "user_id", ws.user_id())
        .filter_map(|b| {
            let user_id = b.id_field("blocked_id")?;
            let name = ws.row(ModelKind::User, user_id)?.str("name").to_string();
            Some(Blocked {
                user_id,
                name,
                blocked_at: b.int("created_at"),
            })
        })
        .collect();
    blocked.sort_by_key(|b| (std::cmp::Reverse(b.blocked_at), b.user_id));
    Json(blocked)
}

#[derive(Deserialize)]
struct BlockPath {
    user_id: Uuid,
}

/// Block someone: what they write is hidden from you and notifies you of nothing. They are not
/// told. Blocking again changes nothing.
#[utoipa::path(put, path = "/workspaces/{ws}/blocks/{user_id}", operation_id = "blockUser",
    params(("ws" = Uuid, Path), ("user_id" = Uuid, Path)),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn block(mut ws: Workspace, Path(p): Path<BlockPath>) -> ApiResult<StatusCode> {
    let me = ws.user_id();
    if p.user_id == me {
        return Err(ApiError::bad("you cannot block yourself"));
    }
    let them = ws
        .row(ModelKind::User, p.user_id)
        .ok_or_else(|| ApiError::not_found("person not found"))?;
    if them.int("kind") == USER_AGENT {
        return Err(ApiError::bad("agents cannot be blocked"));
    }
    let id = user_block_id(me, p.user_id);
    if ws.row(ModelKind::UserBlock, id).is_none() {
        let fields = UserBlock {
            id,
            user_id: me,
            blocked_id: p.user_id,
            created_at: ws.now_ms(),
        }
        .to_fields();
        let model = ModelKind::UserBlock;
        ws.write(vec![Op::Insert { model, id, fields }]).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Unblock someone.
#[utoipa::path(delete, path = "/workspaces/{ws}/blocks/{user_id}", operation_id = "unblockUser",
    params(("ws" = Uuid, Path), ("user_id" = Uuid, Path)),
    responses((status = 204)))]
async fn unblock(mut ws: Workspace, Path(p): Path<BlockPath>) -> ApiResult<StatusCode> {
    let id = user_block_id(ws.user_id(), p.user_id);
    if ws.row(ModelKind::UserBlock, id).is_some() {
        let model = ModelKind::UserBlock;
        ws.write(vec![Op::Delete { model, id }]).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}
