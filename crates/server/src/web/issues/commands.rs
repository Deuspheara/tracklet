//! Changing issues: properties, the description, delete and restore.
//!
//! Each command turns a request into sync operations and hands them to the engine, which checks
//! permissions and references and records history, exactly as for the desktop app.
//! Owns: those handlers and their request types.
use super::detail::{IssuePath, detail};
use super::dto::*;
use super::present::{self, Presenter};
use crate::error::*;
use crate::web::common::{ErrorBody, double_option};
use crate::web::rich::{self, Line};
use crate::web::workspace::Workspace;
use axum::{
    Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use utoipa::ToSchema;
use uuid::Uuid;

/// A change of some properties. An absent field is left alone; `null` clears one that can be
/// empty.
#[derive(Default, Deserialize, ToSchema)]
pub struct IssuePatch {
    pub title: Option<String>,
    pub state_id: Option<Uuid>,
    pub priority: Option<i64>,
    #[serde(default, deserialize_with = "double_option")]
    pub assignee_id: Option<Option<Uuid>>,
    /// The agent the issue is handed to, beside whoever it is assigned to.
    #[serde(default, deserialize_with = "double_option")]
    pub delegate_agent_id: Option<Option<Uuid>>,
    pub label_ids: Option<Vec<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub project_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub cycle_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub estimate: Option<Option<i64>>,
    /// Days since 1970-01-01.
    #[serde(default, deserialize_with = "double_option")]
    pub due_on: Option<Option<i64>>,
    /// The issue this one is a part of.
    #[serde(default, deserialize_with = "double_option")]
    pub parent_id: Option<Option<Uuid>>,
}

impl IssuePatch {
    /// The fields of the issue row this patch sets.
    fn fields(self) -> ApiResult<Fields> {
        let mut f = Fields::new();
        let mut set = |name: &str, value: Option<Value>| {
            if let Some(v) = value {
                f.insert(name.to_string(), v);
            }
        };
        let or_null = |v: Option<Option<Uuid>>| v.map(|v| v.map_or(Value::Null, Value::Id));
        let int_or_null = |v: Option<Option<i64>>| v.map(|v| v.map_or(Value::Null, Value::Int));
        let title = self.title.as_deref().map(clean_title).transpose()?;
        set("title", title.map(Value::Str));
        set("state_id", self.state_id.map(Value::Id));
        set("priority", self.priority.map(Value::Int));
        set("assignee_id", or_null(self.assignee_id));
        set("delegate_agent_id", or_null(self.delegate_agent_id));
        set("label_ids", self.label_ids.map(Value::Ids));
        set("project_id", or_null(self.project_id));
        set("cycle_id", or_null(self.cycle_id));
        set("estimate", int_or_null(self.estimate));
        set("due_date", int_or_null(self.due_on));
        set("parent_id", or_null(self.parent_id));
        Ok(f)
    }
}

/// Change an issue's title or properties.
#[utoipa::path(patch, path = "/workspaces/{ws}/issues/{issue}", operation_id = "updateIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = IssuePatch,
    responses((status = 200, body = IssueSummary), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<IssuePatch>,
) -> ApiResult<Json<IssueSummary>> {
    let issue = present::find(&ws, &p.issue)?.clone();
    if let Some(Some(parent)) = b.parent_id {
        check_parent(&ws, issue.id, parent)?;
    }
    let project_changes = b
        .project_id
        .is_some_and(|new| new != issue.id_field("project_id"));
    let fields = b.fields()?;
    let mut ops = vec![];
    if !fields.is_empty() {
        ops.push(Op::Update {
            model: ModelKind::Issue,
            id: issue.id,
            fields,
        });
    }
    if project_changes {
        ops.extend(leave_milestone(&ws, issue.id));
    }
    ws.write(ops).await?;
    let row = present::find(&ws, &issue.id.to_string())?;
    Ok(Json(Presenter::new(&ws).summary(row)))
}

/// An issue cannot be a part of itself, however many steps away.
fn check_parent(ws: &Workspace, issue: Uuid, parent: Uuid) -> ApiResult<()> {
    let mut at = Some(present::find(ws, &parent.to_string())?.id);
    let mut seen = HashSet::new();
    // `seen` ends the walk if the stored parents already loop.
    while let Some(id) = at.filter(|id| seen.insert(*id)) {
        if id == issue {
            return Err(ApiError::bad("an issue cannot be its own ancestor"));
        }
        at = ws
            .row(ModelKind::Issue, id)
            .and_then(|r| r.id_field("parent_id"));
    }
    Ok(())
}

/// A milestone belongs to a project, so it does not follow an issue into another one.
fn leave_milestone(ws: &Workspace, issue: Uuid) -> Option<Op> {
    let id = issue_milestone_id(issue);
    ws.row(ModelKind::IssueMilestone, id)?
        .id_field("milestone_id")?;
    Some(Op::Update {
        model: ModelKind::IssueMilestone,
        id,
        fields: Fields::from([("milestone_id".to_string(), Value::Null)]),
    })
}

#[derive(Deserialize, ToSchema)]
pub struct DescriptionSave {
    pub lines: Vec<Line>,
    /// The `version` of the text this one was edited from.
    pub base_version: String,
}

/// The text changed since it was read; here is the one that stands.
#[derive(Serialize, ToSchema)]
pub struct DescriptionConflict {
    pub error: String,
    pub current: Description,
}

/// Replace the description, unless someone else changed it meanwhile.
#[utoipa::path(put, path = "/workspaces/{ws}/issues/{issue}/description", operation_id = "saveDescription",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = DescriptionSave,
    responses((status = 200, body = Description), (status = 404, body = ErrorBody), (status = 409, body = DescriptionConflict)))]
pub async fn save_description(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<DescriptionSave>,
) -> ApiResult<Response> {
    let issue = present::find(&ws, &p.issue)?;
    let id = issue.id;
    let current = present::description(issue);
    // What was read and sent back unchanged is not an edit.
    if current.lines == b.lines {
        return Ok(Json(current).into_response());
    }
    if current.version != b.base_version {
        let conflict = DescriptionConflict {
            error: "the description changed since you opened it".into(),
            current,
        };
        return Ok((StatusCode::CONFLICT, Json(conflict)).into_response());
    }
    // A change committed between this check and the write is merged with ours by the text's
    // CRDT: both survive, neither is lost.
    let update = rich::replacement(present::stored(issue, "description"), &b.lines)?;
    ws.write(vec![Op::LoroUpdate {
        model: ModelKind::Issue,
        id,
        field: "description".into(),
        update,
    }])
    .await?;
    let row = present::find(&ws, &id.to_string())?;
    Ok(Json(present::description(row)).into_response())
}

/// Delete an issue. It can be restored for a while.
#[utoipa::path(delete, path = "/workspaces/{ws}/issues/{issue}", operation_id = "trashIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    responses((status = 200, body = IssueDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn trash_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.clone();
    if !present::is_deleted(&ws, issue.id) {
        let mark = IssueTrash {
            id: issue_trash_id(issue.id),
            team_id: issue.id_field("team_id").unwrap_or_default(),
            issue_id: issue.id,
            deleted_at: ws.now_ms(),
        };
        let mut ops = vec![];
        if present::is_live(&issue) {
            ops.push(Op::Archive {
                model: ModelKind::Issue,
                id: issue.id,
            });
        }
        ops.push(Op::Insert {
            model: ModelKind::IssueTrash,
            id: mark.id,
            fields: mark.to_fields(),
        });
        ws.write(ops).await?;
    }
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

/// Bring a deleted issue back.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/restore", operation_id = "restoreIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    responses((status = 200, body = IssueDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn restore_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.clone();
    let mut ops = vec![];
    if present::is_deleted(&ws, issue.id) {
        ops.push(Op::Delete {
            model: ModelKind::IssueTrash,
            id: issue_trash_id(issue.id),
        });
    }
    if !present::is_live(&issue) {
        ops.push(Op::Unarchive {
            model: ModelKind::Issue,
            id: issue.id,
        });
    }
    ws.write(ops).await?;
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

pub(super) fn clean_title(title: &str) -> ApiResult<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(ApiError::bad("an issue needs a title"));
    }
    Ok(title.to_string())
}
