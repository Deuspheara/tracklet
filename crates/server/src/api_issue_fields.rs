//! The parts of the public API's issues that are planning: estimate, due date, parent and cycle
//! writes, the search filters on project, label and cycle, and the short form of a result.
//!
//! Owns: `Planning`, `Narrow`, `brief`, `present`. Used by `api`.
use crate::api::{View, resolve_issue};
use crate::api_planning::{NumberOrNone, cycle_id, date_value, find, live};
use crate::error::*;
use model::*;
use serde::{Deserialize, Deserializer};
use serde_json::{Value as J, json};
use std::collections::HashSet;
use utoipa::ToSchema;
use uuid::Uuid;

/// A field that was sent, even as `null`: "clear it" is not "leave it".
pub(crate) fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// The planning fields of an issue write; "none" clears one.
#[derive(Deserialize, Default, ToSchema)]
pub(crate) struct Planning {
    estimate: Option<NumberOrNone>,
    /// `YYYY-MM-DD` or "none".
    due_date: Option<String>,
    /// The issue this one is a part of, or "none".
    parent: Option<String>,
    /// "current", a cycle number, name or id, or "none".
    cycle: Option<String>,
}

impl Planning {
    pub(crate) fn is_empty(&self) -> bool {
        self.estimate.is_none()
            && self.due_date.is_none()
            && self.parent.is_none()
            && self.cycle.is_none()
    }

    /// The fields to write on `issue` of `team`.
    pub(crate) fn fields(
        &self,
        v: &View,
        issue: Uuid,
        team: Uuid,
        now_ms: i64,
    ) -> ApiResult<Fields> {
        let mut f = Fields::new();
        if let Some(estimate) = &self.estimate {
            f.insert("estimate".into(), estimate.value()?);
        }
        if let Some(due) = &self.due_date {
            f.insert("due_date".into(), date_value(due)?);
        }
        if let Some(parent) = &self.parent {
            let value = if parent.eq_ignore_ascii_case("none") {
                Value::Null
            } else {
                Value::Id(parent_of(v, issue, parent)?)
            };
            f.insert("parent_id".into(), value);
        }
        if let Some(cycle) = &self.cycle {
            let value = if cycle.eq_ignore_ascii_case("none") {
                Value::Null
            } else {
                Value::Id(cycle_id(v, team, cycle, now_ms)?)
            };
            f.insert("cycle_id".into(), value);
        }
        Ok(f)
    }
}

/// The issue `wanted` names, if `issue` may be a part of it: no issue is its own ancestor.
fn parent_of(v: &View, issue: Uuid, wanted: &str) -> ApiResult<Uuid> {
    let parent = resolve_issue(v, wanted)
        .ok_or_else(|| ApiError::not_found(format!("issue not found: {wanted}")))?
        .id;
    let mut at = Some(parent);
    // `seen` ends the walk if the stored parents already loop.
    let mut seen = HashSet::new();
    while let Some(id) = at.filter(|id| seen.insert(*id)) {
        if id == issue {
            return Err(ApiError::bad("an issue cannot be its own ancestor"));
        }
        at = v
            .get(ModelKind::Issue, id)
            .and_then(|r| r.id_field("parent_id"));
    }
    Ok(parent)
}

/// The search filters on what an issue belongs to.
pub(crate) struct Narrow {
    /// Project name or id, or "none".
    pub project: Option<String>,
    /// Label name or id.
    pub label: Option<String>,
    /// "current", a cycle number, name or id, or "none".
    pub cycle: Option<String>,
    /// Leave out done and canceled issues.
    pub open: bool,
}

impl Narrow {
    /// A test of the issues that pass.
    pub(crate) fn matcher<'a>(
        &'a self,
        v: &'a View,
        now_ms: i64,
    ) -> ApiResult<impl Fn(&Row) -> bool + 'a> {
        let none = |w: &str| w.eq_ignore_ascii_case("none");
        let project = match self.project.as_deref() {
            Some(p) if none(p) => Some(None),
            Some(p) => Some(Some(find(v, ModelKind::Project, "name", p, live)?.id)),
            None => None,
        };
        let label = match self.label.as_deref() {
            Some(l) => Some(find(v, ModelKind::Label, "name", l, |_| true)?.id),
            None => None,
        };
        // A cycle is a team's: "current" and numbers name one in each team that has it.
        let cycles: Option<Vec<Option<Uuid>>> = match self.cycle.as_deref() {
            Some(c) if none(c) => Some(vec![None]),
            Some(c) => {
                let found: Vec<Option<Uuid>> = v
                    .of(ModelKind::Team)
                    .filter_map(|t| cycle_id(v, t.id, c, now_ms).ok())
                    .map(Some)
                    .collect();
                if found.is_empty() {
                    return Err(ApiError::bad(format!("unknown cycle: {c}")));
                }
                Some(found)
            }
            None => None,
        };
        Ok(move |r: &Row| {
            project.is_none_or(|p| r.id_field("project_id") == p)
                && label.is_none_or(|l| r.ids("label_ids").contains(&l))
                && cycles
                    .as_ref()
                    .is_none_or(|c| c.contains(&r.id_field("cycle_id")))
                && (!self.open
                    || r.id_field("state_id")
                        .and_then(|s| v.get(ModelKind::WorkflowState, s))
                        .is_none_or(|s| s.int("kind") < STATE_DONE))
        })
    }
}

/// A search result without the description and the ids behind the names: `full` is what
/// `issue_json` says.
pub(crate) fn brief(full: J) -> J {
    let mut out = json!({ "state": full["state"]["name"] });
    for key in [
        "identifier",
        "title",
        "priority",
        "project",
        "milestone",
        "cycle",
        "labels",
        "assignee",
        "delegate",
        "parent",
        "estimate",
        "due_date",
    ] {
        let value = &full[key];
        if !value.is_null() && value.as_array().is_none_or(|a| !a.is_empty()) {
            out[key] = value.clone();
        }
    }
    out
}
