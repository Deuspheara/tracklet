//! Before and after of a change an agent asks for, and the state of the issue it was asked
//! about (TRK-444). Both follow what the call would write.
//!
//! Owns: `ChangedField`, `changes`, `fingerprint`.
//! Not allowed: writing, or reading beyond the view it is given.
use crate::api::{Patch, View, change_of, identifier, resolve_issue, resolve_team};
use crate::api_planning::format_day;
use model::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as J;
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

/// Longest value shown, in characters.
const SHOWN: usize = 8_000;

/// One field a call would change, with its values in words, as the journal names them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChangedField {
    /// `title`, `state_id`, `label_ids`, `comment`, and so on.
    pub field: String,
    /// `None`: it had no value.
    pub from: Option<String>,
    /// `None`: it is cleared.
    pub to: Option<String>,
}

fn changed(field: &str, from: Option<String>, to: Option<String>) -> Option<ChangedField> {
    let short = |s: String| match s.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}…", &s[..end]),
        None => s,
    };
    (from != to).then(|| ChangedField {
        field: field.into(),
        from: from.map(short),
        to: to.map(short),
    })
}

fn description(row: &Row) -> String {
    match row.get("description") {
        Some(Value::Bytes(b)) => markdown::to_markdown(&richtext::layout_of(b)),
        _ => String::new(),
    }
}

fn milestone_of(v: &View, issue: Uuid) -> Option<Uuid> {
    v.get(ModelKind::IssueMilestone, issue_milestone_id(issue))
        .and_then(|m| m.id_field("milestone_id"))
}

/// A stored value in words.
fn said(v: &View, field: &str, value: Option<&Value>) -> Option<String> {
    let named = |kind, id: Uuid| {
        v.get(kind, id)
            .map(|r| r.str("name").to_string())
            .filter(|n| !n.is_empty())
    };
    let kind = match field {
        "state_id" => ModelKind::WorkflowState,
        "assignee_id" | "delegate_agent_id" => ModelKind::User,
        "project_id" => ModelKind::Project,
        "cycle_id" => ModelKind::Cycle,
        "milestone" => ModelKind::Milestone,
        _ => ModelKind::Label,
    };
    match value? {
        Value::Null => None,
        Value::Str(s) => Some(s.clone()),
        Value::Int(n) if field == "priority" => usize::try_from(*n)
            .ok()
            .and_then(|i| crate::web::issues::history::PRIORITIES.get(i))
            .map(|p| p.to_string()),
        Value::Int(n) if field == "due_date" => Some(format_day(*n)),
        Value::Int(n) => Some(n.to_string()),
        Value::Id(id) if field == "parent_id" => {
            v.get(ModelKind::Issue, *id).map(|r| identifier(v, r))
        }
        Value::Id(id) if field == "cycle_id" => named(kind, *id).or_else(|| {
            v.get(kind, *id)
                .map(|c| format!("Cycle {}", c.int("number")))
        }),
        Value::Id(id) => named(kind, *id),
        Value::Ids(ids) => {
            let mut names: Vec<String> = ids.iter().filter_map(|id| named(kind, *id)).collect();
            names.sort();
            (!names.is_empty()).then(|| names.join(", "))
        }
        _ => None,
    }
}

/// The input as the public API takes it: the tools say "none" and "me" for some fields.
fn patch(input: &J, acting_for: Uuid) -> Option<Patch> {
    let mut body = input.clone();
    let map = body.as_object_mut()?;
    for key in ["assignee_id", "delegate_agent_id"] {
        match map.get(key).and_then(J::as_str).map(str::trim) {
            Some(w) if w.eq_ignore_ascii_case("none") => {
                map.insert(key.into(), J::Null);
            }
            Some(w) if w.eq_ignore_ascii_case("me") => {
                map.insert(key.into(), J::String(acting_for.to_string()));
            }
            // Sent as null by a model: not asked.
            None => {
                map.remove(key);
            }
            Some(_) => {}
        }
    }
    serde_json::from_value(body).ok()
}

/// What `tool` called with `input` would change, for `acting_for`, as `v` sees it now. `None`:
/// this tool is not shown that way, or it cannot be worked out.
pub(crate) fn changes(
    v: &View,
    tool: &str,
    input: &J,
    acting_for: Uuid,
    now_ms: i64,
) -> Option<Vec<ChangedField>> {
    if tool == "comment" {
        let body = input["body"].as_str()?;
        return Some(
            changed("comment", None, Some(body.into()))
                .into_iter()
                .collect(),
        );
    }
    let row = match tool {
        "create_issue" => Row {
            model: ModelKind::Issue,
            id: Uuid::nil(),
            fields: [(
                "team_id".to_string(),
                Value::Id(resolve_team(v, input["team"].as_str()?)?),
            )]
            .into_iter()
            .collect(),
            groups: vec![],
        },
        "update_issue" | "move_state" => resolve_issue(v, input["issue"].as_str()?)?,
        _ => return None,
    };
    let change = change_of(v, &row, &patch(input, acting_for)?, now_ms).ok()?;
    let mut fields = change.fields;
    if let Some(labels) = &change.labels {
        labels.merge(Some(&row), &mut fields);
    }
    let mut out: Vec<ChangedField> = fields
        .iter()
        .filter_map(|(f, to)| changed(f, said(v, f, row.get(f)), said(v, f, Some(to))))
        .collect();
    for op in &change.ops {
        match op {
            protocol::Op::LoroUpdate { .. } => {
                let from = Some(description(&row)).filter(|d| !d.is_empty());
                let to = input["description"].as_str().filter(|d| !d.is_empty());
                out.extend(changed("description", from, to.map(str::to_string)));
            }
            protocol::Op::Insert { fields, .. } | protocol::Op::Update { fields, .. } => {
                let from = milestone_of(v, row.id).map(Value::Id);
                out.extend(changed(
                    "milestone",
                    said(v, "milestone", from.as_ref()),
                    said(v, "milestone", fields.get("milestone_id")),
                ));
            }
            _ => {}
        }
    }
    Some(out)
}

/// The fields of the issue that a call shows or writes, going by what it was given.
fn touched(tool: &str, input: &J) -> Vec<&'static str> {
    const ASKED: &[(&str, &str)] = &[
        ("description", "description"),
        ("priority", "priority"),
        ("state", "state_id"),
        ("assignee_id", "assignee_id"),
        ("delegate_agent_id", "delegate_agent_id"),
        ("label_ids", "label_ids"),
        ("labels", "label_ids"),
        ("add_labels", "label_ids"),
        ("remove_labels", "label_ids"),
        ("project", "project_id"),
        ("project", "milestone"),
        ("milestone", "milestone"),
        ("estimate", "estimate"),
        ("due_date", "due_date"),
        ("parent", "parent_id"),
        ("cycle", "cycle_id"),
    ];
    if !matches!(tool, "update_issue" | "move_state") {
        return vec![];
    }
    ASKED
        .iter()
        .filter(|(asked, _)| !input[*asked].is_null())
        .map(|(_, field)| *field)
        .collect()
}

/// The state of `row` as far as the call shows or writes it: another value once that changed.
/// Removing an issue depends on all of it, but its place in a list.
pub(crate) fn fingerprint(v: &View, row: &Row, tool: &str, input: &J) -> String {
    let all = matches!(tool, "archive_issue" | "delete_issue");
    let mut state = Fields::new();
    state.insert("title".into(), Value::Str(row.str("title").into()));
    let wanted: Vec<&str> = match all {
        true => row
            .fields
            .keys()
            .map(String::as_str)
            .filter(|f| *f != "sort_key")
            .collect(),
        false => touched(tool, input),
    };
    for field in wanted {
        let value = match field {
            "description" => Value::Str(description(row)),
            "milestone" => milestone_of(v, row.id).map_or(Value::Null, Value::Id),
            _ => row.get(field).cloned().unwrap_or(Value::Null),
        };
        state.insert(field.into(), value);
    }
    let bytes = serde_json::to_vec(&state).unwrap_or_default();
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
