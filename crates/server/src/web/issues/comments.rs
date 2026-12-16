//! Comments of an issue, and emoji reactions on the issue or a comment.
//!
//! Owns: `of_issue`, `reactions`, the comment and reaction handlers.
use super::detail::{IssuePath, detail};
use super::dto::*;
use super::present::{self, stored};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::rich::{self, Line};
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use protocol::Op;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// Longest comment accepted, in bytes of text.
const COMMENT_MAX: usize = 64_000;

/// Oldest first.
pub fn of_issue(ws: &Workspace, issue: Uuid) -> Vec<IssueComment> {
    let mut found: Vec<IssueComment> = ws
        .rows_of(ModelKind::Comment, "issue_id", issue)
        .map(|c| IssueComment {
            id: c.id,
            author_id: c.id_field("author_id").unwrap_or_default(),
            lines: rich::read(stored(c, "body")),
            parent_id: c.id_field("parent_id"),
            created_at: c.int("created_at"),
            reactions: reactions(ws, issue, Some(c.id)),
        })
        .collect();
    found.sort_by_key(|c| (c.created_at, c.id));
    found
}

/// The reactions on a comment, or on the issue itself when `comment` is `None`, counted per
/// emoji in the order each was first used.
pub fn reactions(ws: &Workspace, issue: Uuid, comment: Option<Uuid>) -> Vec<ReactionCount> {
    let mut rows: Vec<&Row> = ws
        .rows_of(ModelKind::Reaction, "issue_id", issue)
        .filter(|r| r.id_field("comment_id") == comment)
        .collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    let mut counted: Vec<ReactionCount> = vec![];
    for r in rows {
        let emoji = r.str("emoji");
        let mine = r.id_field("user_id") == Some(ws.user_id());
        match counted.iter_mut().find(|c| same_emoji(&c.emoji, emoji)) {
            Some(c) => {
                c.count += 1;
                c.mine |= mine;
            }
            None => counted.push(ReactionCount {
                emoji: emoji.to_string(),
                count: 1,
                mine,
            }),
        }
    }
    counted
}

#[derive(Deserialize, ToSchema)]
pub struct NewComment {
    /// Chosen by an app that shows the comment before the server has it; made here when absent.
    pub id: Option<Uuid>,
    pub lines: Vec<Line>,
    /// The comment this one answers.
    pub parent_id: Option<Uuid>,
}

/// Comment on an issue.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/comments", operation_id = "addComment",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = NewComment,
    responses((status = 200, body = IssueDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn add_comment(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<NewComment>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.clone();
    // Said already, by a request whose answer was lost.
    let said = b.id.is_some_and(|id| {
        ws.row(ModelKind::Comment, id).is_some_and(|c| {
            c.id_field("author_id") == Some(ws.user_id())
                && c.id_field("issue_id") == Some(issue.id)
        })
    });
    if !said {
        let id = b.id.unwrap_or_else(|| ws.new_id());
        let op = new_comment(&ws, &issue, id, &b.lines, b.parent_id)?;
        ws.write(vec![op]).await?;
    }
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

/// The operation that comments on `issue` as the caller.
pub(super) fn new_comment(
    ws: &Workspace,
    issue: &Row,
    id: Uuid,
    lines: &[Line],
    parent_id: Option<Uuid>,
) -> ApiResult<Op> {
    check_length(lines)?;
    let comment = model::Comment {
        id,
        team_id: issue.id_field("team_id").unwrap_or_default(),
        issue_id: issue.id,
        author_id: ws.user_id(),
        body: LoroBytes(rich::snapshot(lines)?),
        parent_id,
        created_at: ws.now_ms(),
    };
    Ok(Op::Insert {
        model: ModelKind::Comment,
        id,
        fields: comment.to_fields(),
    })
}

#[derive(Deserialize)]
pub struct CommentPath {
    pub issue: String,
    pub comment: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct CommentEdit {
    pub lines: Vec<Line>,
}

/// Rewrite a comment (your own, unless you are an admin).
#[utoipa::path(put, path = "/workspaces/{ws}/issues/{issue}/comments/{comment}", operation_id = "editComment",
    params(("ws" = Uuid, Path), ("issue" = String, Path), ("comment" = Uuid, Path)),
    request_body = CommentEdit,
    responses((status = 200, body = IssueDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn edit_comment(
    mut ws: Workspace,
    Path(p): Path<CommentPath>,
    Json(b): Json<CommentEdit>,
) -> ApiResult<Json<IssueDetail>> {
    check_length(&b.lines)?;
    let comment = of_path(&ws, &p)?;
    if rich::read(stored(comment, "body")) != b.lines {
        let update = rich::replacement(stored(comment, "body"), &b.lines)?;
        ws.write(vec![Op::LoroUpdate {
            model: ModelKind::Comment,
            id: p.comment,
            field: "body".into(),
            update,
        }])
        .await?;
    }
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

/// The comment named by a path, which must be on its issue.
fn of_path<'a>(ws: &'a Workspace, p: &CommentPath) -> ApiResult<&'a Row> {
    let issue = present::find(ws, &p.issue)?.id;
    ws.row(ModelKind::Comment, p.comment)
        .filter(|c| c.id_field("issue_id") == Some(issue))
        .ok_or_else(|| ApiError::not_found("comment not found"))
}

fn check_length(lines: &[Line]) -> ApiResult<()> {
    let spans = || lines.iter().flat_map(|l| &l.spans);
    let blank = spans().all(|s| s.text.trim().is_empty());
    if blank || spans().map(|s| s.text.len()).sum::<usize>() > COMMENT_MAX {
        return Err(ApiError::bad("a comment must be 1 to 64000 bytes"));
    }
    Ok(())
}

/// Delete a comment (your own, unless you are an admin).
#[utoipa::path(delete, path = "/workspaces/{ws}/issues/{issue}/comments/{comment}", operation_id = "deleteComment",
    params(("ws" = Uuid, Path), ("issue" = String, Path), ("comment" = Uuid, Path)),
    responses((status = 200, body = IssueDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn delete_comment(
    mut ws: Workspace,
    Path(p): Path<CommentPath>,
) -> ApiResult<Json<IssueDetail>> {
    of_path(&ws, &p)?;
    ws.write(vec![Op::Delete {
        model: ModelKind::Comment,
        id: p.comment,
    }])
    .await?;
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

#[derive(Deserialize, ToSchema)]
pub struct ReactionToggle {
    pub emoji: String,
    /// Absent to react to the issue itself.
    pub comment_id: Option<Uuid>,
}

/// Add your reaction, or take it back if it is already there.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/reactions", operation_id = "toggleReaction",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = ReactionToggle,
    responses((status = 200, body = IssueDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn toggle_reaction(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<ReactionToggle>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.clone();
    let user = ws.user_id();
    // The id depends on who, what and which emoji: toggling twice meets the same row.
    let id = reaction_id(user, issue.id, b.comment_id, &b.emoji);
    let op = match ws.row(ModelKind::Reaction, id) {
        Some(_) => Op::Delete {
            model: ModelKind::Reaction,
            id,
        },
        None => Op::Insert {
            model: ModelKind::Reaction,
            id,
            fields: Reaction {
                id,
                team_id: issue.id_field("team_id").unwrap_or_default(),
                issue_id: issue.id,
                comment_id: b.comment_id,
                user_id: user,
                emoji: b.emoji,
                created_at: ws.now_ms(),
            }
            .to_fields(),
        },
    };
    ws.write(vec![op]).await?;
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}
