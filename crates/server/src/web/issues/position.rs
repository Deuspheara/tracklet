//! The order of issues set by hand: sub-issues under their parent, and cards in a column.
//!
//! Owns: `PUT …/issues/{issue}/position` and `…/rank`.
use super::detail::{IssuePath, detail};
use super::dto::IssueDetail;
use super::present;
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path, http::StatusCode};
use model::*;
use protocol::Op;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct Position {
    /// The sibling it goes in front of; absent, it goes last.
    pub before: Option<Uuid>,
}

/// Move a sub-issue among those of its parent. Answers with the parent.
#[utoipa::path(put, path = "/workspaces/{ws}/issues/{issue}/position", operation_id = "placeSubIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = Position,
    responses((status = 200, body = IssueDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn place_sub_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<Position>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?;
    let id = issue.id;
    let parent = issue
        .id_field("parent_id")
        .ok_or_else(|| ApiError::bad("the issue is not a sub-issue"))?;
    let mut siblings: Vec<(&str, Uuid)> = ws
        .rows_of(ModelKind::Issue, "parent_id", parent)
        .filter(|r| r.id != id)
        .map(|r| (r.str("sort_key"), r.id))
        .collect();
    siblings.sort_unstable();
    let at = match b.before {
        Some(before) => siblings
            .iter()
            .position(|s| s.1 == before)
            .ok_or_else(|| ApiError::bad("`before` is not one of its siblings"))?,
        None => siblings.len(),
    };
    let others: Vec<Uuid> = siblings.iter().map(|s| s.1).collect();
    let ops = placed(&ws, id, &others, at);
    ws.write(ops).await?;
    let row = present::find(&ws, &parent.to_string())?;
    Ok(Json(detail(&ws, row).await))
}

/// Where among the issues of a column, in the order they are shown, one is dropped.
#[derive(Deserialize, ToSchema)]
pub struct Rank {
    /// The column's other issues, first to last.
    pub others: Vec<Uuid>,
    /// How many of them come before it.
    pub index: usize,
}

/// Most issues a column is ordered among.
const MOST: usize = 2000;

/// Give an issue its place by hand among those shown with it, as a board does.
#[utoipa::path(put, path = "/workspaces/{ws}/issues/{issue}/rank", operation_id = "rankIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = Rank,
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn rank_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<Rank>,
) -> ApiResult<StatusCode> {
    let id = present::find(&ws, &p.issue)?.id;
    if b.others.len() > MOST || b.others.contains(&id) {
        return Err(ApiError::bad("not a list of the other issues"));
    }
    if b.others
        .iter()
        .any(|other| ws.row(ModelKind::Issue, *other).is_none())
    {
        return Err(ApiError::not_found("issue not found"));
    }
    let ops = placed(&ws, id, &b.others, b.index);
    ws.write(ops).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The writes that put `id` after the first `index` of `others`, which are in their order; any
/// that share the key before the gap move up with it, as on the desktop.
fn placed(ws: &Workspace, id: Uuid, others: &[Uuid], index: usize) -> Vec<Op> {
    let keys: Vec<String> = others
        .iter()
        .map(|other| {
            ws.row(ModelKind::Issue, *other)
                .map_or_else(String::new, |r| r.str("sort_key").to_string())
        })
        .collect();
    let (fresh, shifted) = fracindex::for_insert(&keys, index, 1);
    let key = |id: Uuid, sort_key: String| Op::Update {
        model: ModelKind::Issue,
        id,
        fields: Fields::from([("sort_key".to_string(), Value::Str(sort_key))]),
    };
    fresh
        .into_iter()
        .map(|sort_key| key(id, sort_key))
        .chain(
            shifted
                .into_iter()
                .map(|(i, sort_key)| key(others[i], sort_key)),
        )
        .collect()
}
