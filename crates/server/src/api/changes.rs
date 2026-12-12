//! What a patch writes on one issue.
//!
//! Owns: `Patch`, `Change`, `change_of`.
//! Must not: write anything: callers run the operations.
use super::resolve::resolve_state;
use super::*;
use crate::api_issue_fields::{Planning, present};
use crate::api_projects::{milestone_op, resolve_labels, resolve_project};

#[derive(Deserialize, Default, ToSchema)]
#[schema(as = IssuePatch)]
pub struct Patch {
    pub workspace: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<i64>,
    pub state: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub assignee_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "present")]
    pub delegate_agent_id: Option<Option<Uuid>>,
    pub label_ids: Option<Vec<Uuid>>,
    /// Replace the labels, by name or id.
    pub labels: Option<Vec<String>>,
    /// Add these labels (by name or id) to the issue's current ones, merged on the server: a
    /// label someone else adds meanwhile is kept. After `labels` or `label_ids` when given.
    pub add_labels: Option<Vec<String>>,
    /// Take these labels (by name or id) off the issue, merged on the server like `add_labels`.
    pub remove_labels: Option<Vec<String>>,
    /// Project name or id, or "none".
    pub project: Option<String>,
    /// Milestone name or id inside the project, or "none".
    pub milestone: Option<String>,
    #[serde(flatten)]
    pub(super) planning: Planning,
}

/// What a `Patch` writes on one issue, with names resolved in the issue's own team.
pub(crate) struct Change {
    /// The issue's own fields, `label_ids` not yet merged with `labels`.
    pub fields: Fields,
    /// Labels to add and take off, merged when written.
    pub labels: Option<crate::api_labels::LabelEdit>,
    /// The other writes: the description, the milestone.
    pub ops: Vec<Op>,
}

/// What `b` writes on issue `r`. Shared by `updateIssue` and the bulk update.
pub(crate) fn change_of(v: &View, r: &Row, b: &Patch, now_ms: i64) -> ApiResult<Change> {
    let mut f = Fields::new();
    if let Some(t) = &b.title {
        f.insert("title".into(), Value::Str(t.clone()));
    }
    if let Some(p) = b.priority {
        f.insert("priority".into(), Value::Int(p));
    }
    let team = r.id_field("team_id").unwrap_or_default();
    if let Some(s) = &b.state {
        f.insert(
            "state_id".into(),
            Value::Id(resolve_state(v, team, s).ok_or_else(|| ApiError::bad("unknown state"))?),
        );
    }
    if let Some(x) = b.assignee_id {
        f.insert("assignee_id".into(), x.map_or(Value::Null, Value::Id));
    }
    if let Some(x) = b.delegate_agent_id {
        f.insert("delegate_agent_id".into(), x.map_or(Value::Null, Value::Id));
    }
    if let Some(l) = &b.label_ids {
        f.insert("label_ids".into(), Value::Ids(l.clone()));
    }
    if let Some(l) = &b.labels {
        f.insert("label_ids".into(), Value::Ids(resolve_labels(v, team, l)?));
    }
    let labels = crate::api_labels::LabelEdit::new(
        v,
        team,
        b.add_labels.as_deref(),
        b.remove_labels.as_deref(),
    )?;
    let mut project = r.id_field("project_id");
    if let Some(p) = &b.project {
        project = if p.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(resolve_project(v, p)?)
        };
        f.insert("project_id".into(), project.map_or(Value::Null, Value::Id));
    }
    f.extend(b.planning.fields(v, r.id, team, now_ms)?);
    // A milestone belongs to a project, so it does not follow an issue into another one.
    let left = project != r.id_field("project_id")
        && v.get(ModelKind::IssueMilestone, issue_milestone_id(r.id))
            .is_some_and(|m| m.id_field("milestone_id").is_some());
    let milestone = match b.milestone.as_deref().or(left.then_some("none")) {
        Some(m) => Some(milestone_op(v, r.id, team, project, m)?),
        None => None,
    };
    let mut ops = vec![];
    if let Some(d) = &b.description {
        let cur = match r.get("description") {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        };
        // What was read and sent back unchanged is not an edit.
        if markdown::to_markdown(&richtext::layout_of(&cur)) != *d {
            ops.push(Op::LoroUpdate {
                model: ModelKind::Issue,
                id: r.id,
                field: "description".into(),
                update: markdown::replace_markdown(&cur, d),
            });
        }
    }
    ops.extend(milestone);
    Ok(Change {
        fields: f,
        labels,
        ops,
    })
}

impl Patch {
    /// Whether it asks for no change at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.priority.is_none()
            && self.state.is_none()
            && self.assignee_id.is_none()
            && self.delegate_agent_id.is_none()
            && self.label_ids.is_none()
            && self.labels.is_none()
            && self.add_labels.is_none()
            && self.remove_labels.is_none()
            && self.project.is_none()
            && self.milestone.is_none()
            && self.planning.is_empty()
    }
}
