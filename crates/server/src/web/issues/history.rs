//! The recorded changes of an issue, with ids resolved to the names people read.
//!
//! Owns: `of_issue`, `entry`, `first_started`.
use super::dto::Activity;
use super::present::identifier;
use crate::web::workspace::Workspace;
use model::*;
use std::collections::HashMap;
use uuid::Uuid;

pub(crate) const PRIORITIES: [&str; 5] = ["No priority", "Urgent", "High", "Medium", "Low"];

/// Oldest first.
pub fn of_issue(ws: &Workspace, issue: Uuid) -> Vec<Activity> {
    let mut found: Vec<Activity> = ws
        .rows_of(ModelKind::IssueHistory, "issue_id", issue)
        .map(|r| entry(ws, r))
        .collect();
    found.sort_by_key(|a| (a.created_at, a.id));
    found
}

/// When each issue was first given a status of work in progress.
pub fn first_started(ws: &Workspace) -> HashMap<Uuid, i64> {
    let mut started: HashMap<Uuid, i64> = HashMap::new();
    for change in ws.rows(ModelKind::IssueHistory) {
        if change.str("field") != "state_id" {
            continue;
        }
        let to = change
            .get("to_value")
            .and_then(Value::as_str)
            .and_then(|v| Uuid::parse_str(v).ok())
            .and_then(|id| ws.row(ModelKind::WorkflowState, id));
        if let Some(issue) = change.id_field("issue_id")
            && to.is_some_and(|state| state.int("kind") == STATE_STARTED)
        {
            let at = change.int("created_at");
            started
                .entry(issue)
                .and_modify(|first| *first = (*first).min(at))
                .or_insert(at);
        }
    }
    started
}

/// One history row as people read it.
pub fn entry(ws: &Workspace, r: &Row) -> Activity {
    let field = r.str("field").to_string();
    let actor_id = r.id_field("actor_id").unwrap_or_default();
    let value = |name: &str| {
        r.get(name)
            .and_then(Value::as_str)
            .map(|v| read(ws, &field, v))
    };
    Activity {
        id: r.id,
        actor_id,
        actor_name: actor_name(ws, actor_id),
        from: value("from_value"),
        to: value("to_value"),
        field,
        created_at: r.int("created_at"),
        signature: None,
    }
}

pub(in crate::web) fn actor_name(ws: &Workspace, actor: Uuid) -> String {
    if let Some(name) = connector_actor_name(ws.id(), actor) {
        return name.into();
    }
    if actor == automation_actor_id(ws.id()) {
        return "Tracklet".into();
    }
    name_of(ws, ModelKind::User, actor).unwrap_or_else(|| "Someone".into())
}

fn name_of(ws: &Workspace, model: ModelKind, id: Uuid) -> Option<String> {
    ws.row(model, id).map(|r| r.str("name").to_string())
}

/// A stored history value of `field` as text. Values that name a row become its name; a list of
/// ids becomes a list of names.
fn read(ws: &Workspace, field: &str, stored: &str) -> String {
    let model = match field {
        "state_id" => ModelKind::WorkflowState,
        "assignee_id" | "delegate_agent_id" => ModelKind::User,
        "label_ids" => ModelKind::Label,
        "project_id" => ModelKind::Project,
        "cycle_id" => ModelKind::Cycle,
        "parent_id" => {
            return Uuid::parse_str(stored)
                .ok()
                .and_then(|id| ws.row(ModelKind::Issue, id))
                .map_or_else(|| "an issue".into(), |r| identifier(ws, r));
        }
        "priority" => {
            return stored
                .parse::<usize>()
                .ok()
                .and_then(|p| PRIORITIES.get(p))
                .map_or_else(|| stored.to_string(), ToString::to_string);
        }
        _ => return stored.to_string(),
    };
    stored
        .split(',')
        .filter(|part| !part.is_empty())
        .map(|part| match Uuid::parse_str(part) {
            Ok(id) => name_of(ws, model, id).unwrap_or_else(|| "unknown".into()),
            // Already a name (older rows).
            Err(_) => part.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}
