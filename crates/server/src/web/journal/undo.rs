//! Taking a journal entry back: a changed field gets its old value, an agent's new issue goes to
//! the trash; only when nobody else has worked on the issue since.
//!
//! Owns: `POST /api/web/workspaces/{ws}/journal/{entry}/undo`, `refusal`.
//! Not allowed: writing any other way than through the engine, which checks permissions.
use super::{EntryKind, Line, Why, actor_type, touched};
use crate::change_authors;
use crate::web::cache::Snapshot;
use crate::web::common::ErrorBody;
use crate::web::issues::dto::IssueLink;
use crate::web::issues::present;
use crate::web::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{
    Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use sync_server::Expect;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// How an entry is taken back.
pub(super) enum Way {
    Field(&'static str, Value),
    Trash,
}

#[derive(Serialize, ToSchema)]
pub struct Undone {
    pub issue: IssueLink,
}

/// Why nothing was undone, and the issue to look at.
#[derive(Serialize, ToSchema)]
pub struct NotUndone {
    pub error: String,
    pub why: Why,
    pub issue: IssueLink,
}

#[derive(Deserialize)]
struct EntryPath {
    entry: Uuid,
}

pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(undo))
}

/// A field's value as history writes it.
fn written(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Null | Value::Bytes(_) => None,
        Value::Bool(b) => Some(b.to_string()),
        Value::Int(i) => Some(i.to_string()),
        Value::Str(s) => Some(s.clone()),
        Value::Id(i) => Some(i.to_string()),
        Value::Ids(ids) => Some(
            ids.iter()
                .map(Uuid::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ),
    }
}

/// The ids of a stored list; `None` when it holds anything else (older rows hold names).
fn ids(stored: &str) -> Option<Vec<Uuid>> {
    stored
        .split(',')
        .filter(|p| !p.is_empty())
        .map(|p| Uuid::parse_str(p).ok())
        .collect()
}

fn same(field: &str, now: Option<String>, set: Option<&str>) -> bool {
    if field != "label_ids" {
        return now.as_deref() == set;
    }
    let as_set = |s: &str| ids(s).map(|v| v.into_iter().collect::<BTreeSet<_>>());
    as_set(now.as_deref().unwrap_or_default()) == as_set(set.unwrap_or_default())
}

/// `stored`, the old value of `field`, as the field holds it; `None` if it cannot be read back or
/// names something that is gone.
fn old_value(rows: &Snapshot, field: &str, stored: Option<&str>) -> Option<(&'static str, Value)> {
    let there = |model, id| rows.entry(model, id).is_some();
    let id = |name, model| match stored {
        None => Some((name, Value::Null)),
        Some(s) => {
            let id = Uuid::parse_str(s).ok()?;
            there(model, id).then_some((name, Value::Id(id)))
        }
    };
    let int = |name| match stored {
        None => Some((name, Value::Null)),
        Some(s) => Some((name, Value::Int(s.parse().ok()?))),
    };
    match field {
        "title" => Some(("title", Value::Str(stored?.to_string()))),
        "priority" => int("priority"),
        "estimate" => int("estimate"),
        "due_date" => int("due_date"),
        "state_id" => id("state_id", ModelKind::WorkflowState),
        "assignee_id" => id("assignee_id", ModelKind::User),
        "delegate_agent_id" => id("delegate_agent_id", ModelKind::User),
        "parent_id" => id("parent_id", ModelKind::Issue),
        "project_id" => id("project_id", ModelKind::Project),
        "cycle_id" => id("cycle_id", ModelKind::Cycle),
        "label_ids" => {
            let labels = ids(stored.unwrap_or_default())?;
            labels
                .iter()
                .all(|l| there(ModelKind::Label, *l))
                .then_some(("label_ids", Value::Ids(labels)))
        }
        _ => None,
    }
}

/// How `line` would be taken back, or why not.
pub(super) fn refusal(
    ws: &Workspace,
    rows: &Snapshot,
    line: &Line<'_>,
    through_agent: bool,
) -> Result<Way, Why> {
    let actor = line.actor();
    let kind = actor_type(ws, actor, through_agent);
    match line.kind {
        EntryKind::Comment => Err(Why::NotReversible),
        EntryKind::Created => {
            if kind != super::ActorType::Agent {
                return Err(Why::NotReversible);
            }
            if actor != ws.user_id() && ws.role() < ROLE_ADMIN {
                return Err(Why::NoRight);
            }
            if touched::created_then_touched(rows, line.issue) {
                return Err(Why::TouchedByOthers);
            }
            Ok(Way::Trash)
        }
        EntryKind::Change => {
            // Undoing a connector's or the server's change would have it made again.
            if matches!(
                kind,
                super::ActorType::Connector | super::ActorType::Tracklet
            ) {
                return Err(Why::NotReversible);
            }
            if kind == super::ActorType::Agent && actor != ws.user_id() && ws.role() < ROLE_ADMIN {
                return Err(Why::NoRight);
            }
            let field = line.row.str("field");
            let value = |name| line.row.get(name).and_then(Value::as_str);
            let (name, old) =
                old_value(rows, field, value("from_value")).ok_or(Why::NotReversible)?;
            if !same(name, written(line.issue.get(name)), value("to_value")) {
                return Err(Why::ChangedSince);
            }
            if touched::by_others(rows, line.issue.id, actor, line.at) {
                return Err(Why::TouchedByOthers);
            }
            Ok(Way::Field(name, old))
        }
    }
}

fn refused(why: Why, issue: IssueLink) -> Response {
    let id = &issue.identifier;
    let error = match why {
        Why::ChangedSince => format!("{id} has been changed again since: open it to decide"),
        Why::TouchedByOthers => {
            format!("someone else has worked on {id} since: open it to decide")
        }
        Why::NotReversible => "this cannot be undone".into(),
        Why::NoRight => "only the person it acted for, or an admin, undoes it".into(),
    };
    let status = match why {
        Why::NoRight => StatusCode::FORBIDDEN,
        _ => StatusCode::CONFLICT,
    };
    (status, Json(NotUndone { error, why, issue })).into_response()
}

/// Take back one entry of the journal, if nobody else has worked on its issue since.
#[utoipa::path(post, path = "/workspaces/{ws}/journal/{entry}/undo", operation_id = "undoJournal",
    params(("ws" = Uuid, Path), ("entry" = Uuid, Path)),
    responses((status = 200, body = Undone), (status = 401, body = ErrorBody),
        (status = 403, body = NotUndone), (status = 404, body = ErrorBody),
        (status = 409, body = NotUndone), (status = 422, body = ErrorBody)))]
async fn undo(mut ws: Workspace, Path(p): Path<EntryPath>) -> ApiResult<Response> {
    let found = [
        (ModelKind::IssueHistory, EntryKind::Change),
        (ModelKind::Comment, EntryKind::Comment),
        (ModelKind::Issue, EntryKind::Created),
    ]
    .into_iter()
    .find_map(|(model, kind)| Some((ws.row(model, p.entry)?.clone(), kind)));
    let gone = || ApiError::not_found("no such entry");
    let (row, kind) = found.ok_or_else(gone)?;
    let issue_id = match kind {
        EntryKind::Created => row.id,
        _ => row.id_field("issue_id").ok_or_else(gone)?,
    };
    let issue = ws.row(ModelKind::Issue, issue_id).ok_or_else(gone)?.clone();
    if present::is_deleted(&ws, issue.id) {
        return Err(gone());
    }
    let link = present::link(&ws, &issue);
    let st = ws.state();
    let author = change_authors::of_rows(st, ws.id(), Some(&[row.id])).await?;
    let line = Line {
        at: row.int("created_at"),
        row: &row,
        issue: &issue,
        kind,
    };
    let way = match refusal(&ws, ws.every_row(), &line, author.contains_key(&row.id)) {
        Ok(way) => way,
        Err(why) => return Ok(refused(why, link)),
    };
    let ops = match way {
        Way::Field(name, old) => vec![Op::Update {
            model: ModelKind::Issue,
            id: issue.id,
            fields: [(name.to_string(), old)].into(),
        }],
        Way::Trash => {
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
            ops
        }
    };
    // Refused if the issue moved while we were looking.
    let expect = vec![Expect {
        model: ModelKind::Issue,
        id: issue.id,
        fields: Some(issue.fields.clone()),
    }];
    ws.write_expecting(ops, expect).await?;
    Ok(Json(Undone { issue: link }).into_response())
}
