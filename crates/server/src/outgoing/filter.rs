//! What a subscription, or a polling list, keeps of the events it could hear: new or updated
//! (`actions`), the team, the workflow state of an issue (or of a comment's issue), the status
//! of a project, and the fields an update changed (ADR 0029). Empty means everything.
//!
//! Owns: `Filter`, `Filter::checked`, `Filter::allows`. The team narrows issues and their
//! comments; projects belong to the workspace.
//! Not allowed: IO beyond reading the view it is given.
use super::EVENTS;
use super::events::{Event, Facts};
use crate::api::View;
use crate::api_projects::STATUSES;
use crate::error::*;
use model::ModelKind;
use uuid::Uuid;

/// Most words in one list.
const MOST: usize = 20;
/// Longest word.
const LONGEST: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// `create`, `update` or `remove`.
    pub actions: Vec<String>,
    pub team: Option<Uuid>,
    /// Workflow states, by id or name (a name means that state of every team).
    pub states: Vec<String>,
    /// Project statuses (`backlog`, `planned`, `in_progress`, `completed`, `canceled`).
    pub statuses: Vec<String>,
    /// An update is kept only when it changed one of these fields.
    pub changed: Vec<String>,
}

fn words(what: &str, list: &[String]) -> ApiResult<Vec<String>> {
    if list.len() > MOST {
        return Err(ApiError::bad(format!(
            "`{what}` takes at most {MOST} values"
        )));
    }
    let mut out: Vec<String> = vec![];
    for w in list {
        let w = w.trim();
        if w.is_empty() || w.chars().count() > LONGEST {
            return Err(ApiError::bad(format!(
                "`{what}` takes values of 1 to {LONGEST} characters"
            )));
        }
        if !out.iter().any(|o| o.eq_ignore_ascii_case(w)) {
            out.push(w.to_string());
        }
    }
    Ok(out)
}

impl Filter {
    /// The filter asked for, checked against `view` and the `events` it is for: a state filters
    /// issues and comments, a status filters projects, so each needs its kind among the events.
    pub fn checked(
        view: &View,
        events: &[String],
        team: Option<Uuid>,
        actions: &[String],
        states: &[String],
        statuses: &[String],
        changed: &[String],
    ) -> ApiResult<Filter> {
        let actions = words("actions", actions)?
            .into_iter()
            .map(|a| a.to_ascii_lowercase())
            .collect::<Vec<_>>();
        if let Some(bad) = actions
            .iter()
            .find(|a| !["create", "update", "remove"].contains(&a.as_str()))
        {
            return Err(ApiError::bad(format!(
                "unknown action `{bad}`: `actions` takes create, update or remove"
            )));
        }
        // A removed item has no team or status left to filter by.
        if !actions.is_empty()
            && actions.iter().all(|a| a == "remove")
            && (team.is_some() || !states.is_empty() || !statuses.is_empty())
        {
            return Err(ApiError::bad(
                "a removed item has no team or status: `remove` alone cannot be filtered by them",
            ));
        }
        let states = words("state", states)?;
        if !states.is_empty() && !events.iter().any(|e| e == "issue" || e == "comment") {
            return Err(ApiError::bad(
                "`state` filters issues and comments: listen to one of them",
            ));
        }
        for s in &states {
            let known = view.of(ModelKind::WorkflowState).any(|w| {
                Uuid::parse_str(s).is_ok_and(|id| id == w.id)
                    || w.str("name").eq_ignore_ascii_case(s)
            });
            if !known {
                return Err(ApiError::bad(format!("no such workflow status: {s}")));
            }
        }
        let statuses = words("status", statuses)?
            .into_iter()
            .map(|s| s.to_ascii_lowercase())
            .collect::<Vec<_>>();
        if !statuses.is_empty() && !events.iter().any(|e| e == "project") {
            return Err(ApiError::bad(
                "`status` filters projects: listen to `project`",
            ));
        }
        if let Some(bad) = statuses
            .iter()
            .find(|s| !STATUSES.iter().any(|k| k.0 == s.as_str()))
        {
            return Err(ApiError::bad(format!(
                "unknown project status `{bad}`: backlog, planned, in_progress, completed or canceled"
            )));
        }
        let changed = words("changed", changed)?;
        if changed.iter().any(|c| {
            !c.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        }) {
            return Err(ApiError::bad(
                "`changed` takes field names such as state_id or priority",
            ));
        }
        Ok(Filter {
            actions,
            team,
            states,
            statuses,
            changed,
        })
    }

    /// Whether an event of `kind` and `action` about `facts`, which changed `changed`, is kept.
    pub fn allows(&self, kind: &str, action: &str, facts: &Facts, changed: &[String]) -> bool {
        debug_assert!(EVENTS.contains(&kind));
        let issue_like = kind == "issue" || kind == "comment";
        // A team's issues and their comments; projects are the workspace's.
        if issue_like && self.team.is_some_and(|t| facts.team != Some(t)) {
            return false;
        }
        if !self.actions.is_empty() && !self.actions.iter().any(|a| a == action) {
            return false;
        }
        if issue_like && !self.states.is_empty() {
            let kept = facts.state.as_ref().is_some_and(|(id, name)| {
                self.states
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(name) || Uuid::parse_str(s) == Ok(*id))
            });
            if !kept {
                return false;
            }
        }
        if kind == "project" && !self.statuses.is_empty() {
            let kept = facts
                .status
                .is_some_and(|s| self.statuses.iter().any(|w| w == s));
            if !kept {
                return false;
            }
        }
        // Only updates are asked what they changed.
        !(action == "update"
            && !self.changed.is_empty()
            && !changed.iter().any(|c| self.changed.contains(c)))
    }

    /// Whether `e` is kept.
    pub fn allows_event(&self, e: &Event) -> bool {
        self.allows(e.kind, e.action, &e.facts, &e.changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(state: &str, team: Uuid) -> Facts {
        Facts {
            team: Some(team),
            state: Some((Uuid::nil(), state.into())),
            status: None,
        }
    }

    #[test]
    fn an_empty_filter_keeps_everything_and_each_part_narrows() {
        let team = Uuid::from_u128(1);
        let f = facts("Done", team);
        let none = Filter::default();
        assert!(none.allows("issue", "update", &f, &[]));

        let only_new = Filter {
            actions: vec!["create".into()],
            ..Filter::default()
        };
        assert!(only_new.allows("issue", "create", &f, &[]));
        assert!(!only_new.allows("issue", "update", &f, &[]));

        let done = Filter {
            states: vec!["done".into()],
            ..Filter::default()
        };
        assert!(done.allows("comment", "create", &f, &[]));
        assert!(!done.allows("issue", "create", &facts("Todo", team), &[]));
        // No status to read (a removed issue): not kept.
        assert!(!done.allows("issue", "remove", &Facts::default(), &[]));
        // A state does not filter projects.
        assert!(done.allows("project", "create", &Facts::default(), &[]));

        let moved = Filter {
            changed: vec!["state_id".into()],
            ..Filter::default()
        };
        assert!(moved.allows("issue", "update", &f, &["state_id".into(), "title".into()]));
        assert!(!moved.allows("issue", "update", &f, &["title".into()]));
        // Only updates are asked what they changed.
        assert!(moved.allows("issue", "create", &f, &[]));

        let team_only = Filter {
            team: Some(Uuid::from_u128(2)),
            ..Filter::default()
        };
        assert!(!team_only.allows("issue", "create", &f, &[]));
        assert!(team_only.allows("project", "create", &Facts::default(), &[]));
    }

    #[test]
    fn a_project_status_filters_projects_only() {
        let in_progress = Facts {
            status: Some("in_progress"),
            ..Facts::default()
        };
        let by = Filter {
            statuses: vec!["completed".into()],
            ..Filter::default()
        };
        assert!(!by.allows("project", "update", &in_progress, &[]));
        assert!(by.allows("issue", "update", &Facts::default(), &[]));
        let by = Filter {
            statuses: vec!["in_progress".into()],
            ..Filter::default()
        };
        assert!(by.allows("project", "update", &in_progress, &[]));
    }
}
