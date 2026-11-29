//! Issue rows as the types of `dto`.
//!
//! Owns: `Presenter`, `identifier`, `link`, `find`.
use super::dto::*;
use crate::web::workspace::Workspace;
use crate::{error::*, web::rich};
use model::*;
use uuid::Uuid;

/// Builds summaries.
pub struct Presenter<'a> {
    ws: &'a Workspace,
}

impl<'a> Presenter<'a> {
    pub fn new(ws: &'a Workspace) -> Presenter<'a> {
        Presenter { ws }
    }

    /// How far the sub-issues of `parent` are.
    fn progress(&self, parent: Uuid) -> Progress {
        let mut progress = Progress::default();
        for child in self.ws.rows_of(ModelKind::Issue, "parent_id", parent) {
            if is_live(child) {
                let kind = state_of(self.ws, child).map_or(STATE_BACKLOG, |s| s.int("kind"));
                progress.count(kind);
            }
        }
        progress
    }

    pub fn summary(&self, r: &Row) -> IssueSummary {
        let created_at = r.int("created_at");
        IssueSummary {
            id: r.id,
            identifier: identifier(self.ws, r),
            number: r.int("number"),
            team_id: r.id_field("team_id").unwrap_or_default(),
            title: r.str("title").to_string(),
            state_id: r.id_field("state_id").unwrap_or_default(),
            priority: r.int("priority"),
            assignee_id: r.id_field("assignee_id"),
            delegate_agent_id: r.id_field("delegate_agent_id"),
            creator_id: r.id_field("creator_id").unwrap_or_default(),
            label_ids: r.ids("label_ids").to_vec(),
            project_id: r.id_field("project_id"),
            cycle_id: r.id_field("cycle_id"),
            parent_id: r.id_field("parent_id"),
            milestone_id: self
                .ws
                .row(ModelKind::IssueMilestone, issue_milestone_id(r.id))
                .and_then(|m| m.id_field("milestone_id")),
            estimate: r.get("estimate").and_then(Value::as_int),
            due_on: r.get("due_date").and_then(Value::as_int),
            created_at,
            updated_at: updated_at(self.ws, r),
            state_since: self
                .ws
                .row(ModelKind::IssueActivity, issue_activity_id(r.id))
                .map_or(created_at, |a| a.int("state_since")),
            sub_issues: self.progress(r.id),
        }
    }
}

/// Not archived (deleted issues are archived too).
pub fn is_live(r: &Row) -> bool {
    r.get("archived_at").is_none_or(Value::is_null)
}

pub fn is_deleted(ws: &Workspace, issue: Uuid) -> bool {
    ws.row(ModelKind::IssueTrash, issue_trash_id(issue))
        .is_some()
}

pub fn state_of<'a>(ws: &'a Workspace, issue: &Row) -> Option<&'a Row> {
    ws.row(ModelKind::WorkflowState, issue.id_field("state_id")?)
}

/// When the issue last changed (the server keeps this beside the issue).
pub fn updated_at(ws: &Workspace, issue: &Row) -> i64 {
    ws.row(ModelKind::IssueActivity, issue_activity_id(issue.id))
        .map_or_else(|| issue.int("created_at"), |a| a.int("updated_at"))
}

pub fn identifier(ws: &Workspace, issue: &Row) -> String {
    let team = issue
        .id_field("team_id")
        .and_then(|t| ws.row(ModelKind::Team, t));
    format!(
        "{}-{}",
        team.map_or("?", |t| t.str("key")),
        issue.int("number")
    )
}

pub fn link(ws: &Workspace, issue: &Row) -> IssueLink {
    IssueLink {
        id: issue.id,
        identifier: identifier(ws, issue),
        title: issue.str("title").to_string(),
        state_id: issue.id_field("state_id").unwrap_or_default(),
    }
}

/// The issue named by an id or an identifier such as `ENG-12`.
pub fn find<'a>(ws: &'a Workspace, id_or_key: &str) -> ApiResult<&'a Row> {
    let found = match Uuid::parse_str(id_or_key) {
        Ok(id) => ws.row(ModelKind::Issue, id),
        Err(_) => by_identifier(ws, id_or_key),
    };
    found.ok_or_else(|| ApiError::not_found("issue not found"))
}

fn by_identifier<'a>(ws: &'a Workspace, identifier: &str) -> Option<&'a Row> {
    let (key, number) = identifier.rsplit_once('-')?;
    let number: i64 = number.parse().ok()?;
    let team = ws
        .rows(ModelKind::Team)
        .find(|t| t.str("key").eq_ignore_ascii_case(key))?
        .id;
    ws.rows_numbered(ModelKind::Issue, "number", number)
        .find(|r| r.id_field("team_id") == Some(team))
}

/// The stored bytes of a rich-text field.
pub fn stored<'a>(row: &'a Row, field: &str) -> &'a [u8] {
    match row.get(field) {
        Some(Value::Bytes(b)) => b,
        _ => &[],
    }
}

pub fn description(issue: &Row) -> Description {
    let lines = rich::read(stored(issue, "description"));
    Description {
        version: rich::version(&lines),
        lines,
    }
}
