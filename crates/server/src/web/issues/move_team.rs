//! Moving an issue to another team.
//!
//! An issue's team never changes in place, so a move is, as on the desktop: insert a copy in the
//! new team (with a new number), re-point its sub-issues and relations, delete the original, all
//! in one transaction. The engine sees that pair and writes the comments, files, history,
//! reactions, milestone, reminders and code links again on the copy
//! (`sync_server/src/engine/moves.rs`).
//! Owns: the move handler, `MoveIssue`.
use super::detail::IssuePath;
use super::dto::IssueSummary;
use super::present::{self, Presenter};
use super::relations::touching;
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use protocol::Op;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct MoveIssue {
    /// The team the issue goes to.
    pub team_id: Uuid,
}

/// Move an issue to another team. It gets a new identifier there and keeps its comments, files
/// and history; team labels and its cycle stay behind. Answers the issue in its new team.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/move", operation_id = "moveIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = MoveIssue,
    responses((status = 200, body = IssueSummary), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn move_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<MoveIssue>,
) -> ApiResult<Json<IssueSummary>> {
    // Copied as it is kept: the row of someone the caller blocked would copy the placeholder.
    let found = present::find(&ws, &p.issue)?.id;
    let original = ws
        .stored(ModelKind::Issue, found)
        .ok_or_else(|| ApiError::not_found("issue not found"))?
        .clone();
    ws.row(ModelKind::Team, b.team_id)
        .ok_or_else(|| ApiError::not_found("team not found"))?;
    if original.id_field("team_id") == Some(b.team_id) {
        return Err(ApiError::bad("the issue is already in that team"));
    }
    let id = ws.new_id();
    let ops = move_ops(&ws, &original, b.team_id, id)?;
    ws.write(ops).await?;
    let row = present::find(&ws, &id.to_string())?;
    Ok(Json(Presenter::new(&ws).summary(row)))
}

/// The writes that replace `original` by `id` in `team`.
fn move_ops(ws: &Workspace, original: &Row, team: Uuid, id: Uuid) -> ApiResult<Vec<Op>> {
    let mut fields = original.fields.clone();
    let first = ws
        .rows_of(ModelKind::Issue, "team_id", team)
        .map(|r| r.str("sort_key"))
        .min();
    // Team labels stay behind; workspace labels travel.
    let labels: Vec<Uuid> = original
        .ids("label_ids")
        .iter()
        .copied()
        .filter(|l| {
            ws.row(ModelKind::Label, *l)
                .is_some_and(|x| x.id_field("team_id").is_none())
        })
        .collect();
    // A parent the mover cannot read is not kept.
    let parent = original
        .id_field("parent_id")
        .filter(|p| ws.row(ModelKind::Issue, *p).is_some())
        .map_or(Value::Null, Value::Id);
    for (name, value) in [
        ("id", Value::Id(id)),
        ("team_id", Value::Id(team)),
        // Only the caller may make an issue; the engine gives the copy back its maker.
        ("creator_id", Value::Id(ws.user_id())),
        // Assigned by the engine.
        ("number", Value::Int(0)),
        (
            "state_id",
            Value::Id(same_kind_of_state(ws, original, team)?),
        ),
        ("label_ids", Value::Ids(labels)),
        ("parent_id", parent),
        // Cycles belong to a team.
        ("cycle_id", Value::Null),
        ("sort_key", Value::Str(fracindex::between(None, first))),
        ("archived_at", Value::Null),
    ] {
        fields.insert(name.to_string(), value);
    }
    let mut ops = vec![Op::Insert {
        model: ModelKind::Issue,
        id,
        fields,
    }];
    for child in ws.rows_of(ModelKind::Issue, "parent_id", original.id) {
        ops.push(Op::Update {
            model: ModelKind::Issue,
            id: child.id,
            fields: Fields::from([("parent_id".to_string(), Value::Id(id))]),
        });
    }
    let relations: Vec<Row> = touching(ws, original.id).cloned().collect();
    for relation in relations {
        ops.extend(repoint(ws, &relation, original.id, id, team));
    }
    ops.push(Op::Delete {
        model: ModelKind::Issue,
        id: original.id,
    });
    Ok(ops)
}

/// A relation of the moved issue written again on its copy; it belongs to the team of the
/// issue it starts from. Left to the delete when the other issue cannot be read.
fn repoint(ws: &Workspace, relation: &Row, from: Uuid, to: Uuid, team: Uuid) -> Vec<Op> {
    let swap = |end: Uuid| if end == from { to } else { end };
    let a = relation.id_field("issue_id").unwrap_or_default();
    let b = relation.id_field("related_issue_id").unwrap_or_default();
    let other = if a == from { b } else { a };
    let mut ops = vec![Op::Delete {
        model: ModelKind::IssueRelation,
        id: relation.id,
    }];
    let Some(other_row) = ws.row(ModelKind::Issue, other) else {
        return ops;
    };
    let team_id = if a == from {
        team
    } else {
        other_row.id_field("team_id").unwrap_or(team)
    };
    let id = Uuid::now_v7();
    ops.push(Op::Insert {
        model: ModelKind::IssueRelation,
        id,
        fields: IssueRelation {
            id,
            team_id,
            issue_id: swap(a),
            related_issue_id: swap(b),
            kind: relation.int("kind"),
        }
        .to_fields(),
    });
    ops
}

/// A status of `team` of the same kind as the issue's, else the team's first "todo".
fn same_kind_of_state(ws: &Workspace, original: &Row, team: Uuid) -> ApiResult<Uuid> {
    let kind = original
        .id_field("state_id")
        .and_then(|s| ws.row(ModelKind::WorkflowState, s))
        .map(|s| s.int("kind"));
    let states: Vec<&Row> = ws
        .rows_of(ModelKind::WorkflowState, "team_id", team)
        .collect();
    let by_position = |s: &&&Row| s.str("position").to_string();
    states
        .iter()
        .filter(|s| Some(s.int("kind")) == kind)
        .min_by_key(by_position)
        .or_else(|| {
            states
                .iter()
                .min_by_key(|s| (s.int("kind") != STATE_TODO, s.str("position").to_string()))
        })
        .map(|s| s.id)
        .ok_or_else(|| ApiError::bad("team has no workflow states"))
}
