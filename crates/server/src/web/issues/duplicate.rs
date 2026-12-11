//! Copying an issue.
//!
//! Owns: the duplicate handler.
use super::detail::IssuePath;
use super::dto::IssueSummary;
use super::present::{self, Presenter};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path, http::StatusCode};
use model::*;
use protocol::Op;

/// A new issue titled "Copy of …" with the same text and properties, first in its list.
/// Comments, relations and sub-issues stay with the original.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/duplicate", operation_id = "duplicateIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    responses((status = 200, body = IssueSummary), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn duplicate_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
) -> ApiResult<Json<IssueSummary>> {
    let original = present::find(&ws, &p.issue)?.clone();
    // A copy would be the caller's own issue, holding what they chose not to see.
    if ws.hides(ModelKind::Issue, original.id) {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "unblock the person who made this issue before copying it".into(),
        ));
    }
    let team = original.id_field("team_id").unwrap_or_default();
    let id = ws.new_id();
    let first = ws
        .rows_of(ModelKind::Issue, "team_id", team)
        .map(|r| r.str("sort_key"))
        .min();
    // Everything the original says about itself, except what makes it that issue.
    let mut fields = original.fields.clone();
    let title = format!("Copy of {}", original.str("title"));
    for (name, value) in [
        ("id", Value::Id(id)),
        // Assigned by the engine.
        ("number", Value::Int(0)),
        ("title", Value::Str(title)),
        ("sort_key", Value::Str(fracindex::between(None, first))),
        ("creator_id", Value::Id(ws.user_id())),
        ("created_at", Value::Int(ws.now_ms())),
        ("archived_at", Value::Null),
    ] {
        fields.insert(name.to_string(), value);
    }
    ws.write(vec![Op::Insert {
        model: ModelKind::Issue,
        id,
        fields,
    }])
    .await?;
    let row = present::find(&ws, &id.to_string())?;
    Ok(Json(Presenter::new(&ws).summary(row)))
}
