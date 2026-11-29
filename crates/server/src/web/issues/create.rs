//! Filing a new issue, with its sub-issues and, if it repeats, the series that files the next
//! ones. All of it is one transaction.
//!
//! Owns: the create handler, `NewIssue`.
use super::commands::clean_title;
use super::dto::*;
use super::present::{self, Presenter};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::rich::{self, Line};
use crate::web::workspace::Workspace;
use axum::Json;
use model::*;
use protocol::Op;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;

#[derive(Deserialize, ToSchema)]
pub struct Repeat {
    /// 0 day, 1 week, 2 month, 3 year.
    pub unit: i64,
    /// Every how many of them, 1 to 365.
    pub every: i64,
}

#[derive(Deserialize, ToSchema)]
pub struct NewIssue {
    /// Chosen by an app that shows the issue before the server has it; made here when absent.
    pub id: Option<Uuid>,
    pub team_id: Uuid,
    pub title: String,
    pub description: Option<Vec<Line>>,
    /// The team's first "todo" status when absent.
    pub state_id: Option<Uuid>,
    pub priority: Option<i64>,
    pub assignee_id: Option<Uuid>,
    /// The agent the issue is handed to.
    pub delegate_agent_id: Option<Uuid>,
    #[serde(default)]
    pub label_ids: Vec<Uuid>,
    pub project_id: Option<Uuid>,
    pub cycle_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub estimate: Option<i64>,
    /// Days since 1970-01-01.
    pub due_on: Option<i64>,
    /// Titles of sub-issues to file under it; blank ones are left out.
    #[serde(default)]
    pub sub_issues: Vec<String>,
    /// File it again on this schedule, counted from its due date (today when it has none).
    pub repeat: Option<Repeat>,
}

/// File a new issue.
#[utoipa::path(post, path = "/workspaces/{ws}/issues", operation_id = "createIssue",
    params(("ws" = Uuid, Path)),
    request_body = NewIssue,
    responses((status = 200, body = IssueSummary), (status = 400, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_issue(
    mut ws: Workspace,
    Json(b): Json<NewIssue>,
) -> ApiResult<Json<IssueSummary>> {
    ws.row(ModelKind::Team, b.team_id)
        .ok_or_else(|| ApiError::not_found("team not found"))?;
    let titles: Vec<String> = b
        .sub_issues
        .iter()
        .filter(|t| !t.trim().is_empty())
        .map(|t| clean_title(t))
        .collect::<ApiResult<_>>()?;
    if titles.len() > MAX_SUB_ISSUES {
        return Err(ApiError::bad("at most 50 sub-issues at once"));
    }
    // Filed already, by a request whose answer was lost.
    if let Some(row) = b.id.and_then(|id| ws.row(ModelKind::Issue, id))
        && row.id_field("creator_id") == Some(ws.user_id())
    {
        return Ok(Json(Presenter::new(&ws).summary(row)));
    }
    let lines = b.description.as_deref().unwrap_or_default();
    let now = ws.now_ms();
    let state_id = match b.state_id {
        Some(id) => id,
        None => default_state(&ws, b.team_id)?,
    };
    let due = b
        .due_on
        .or_else(|| b.repeat.as_ref().map(|_| now.div_euclid(DAY_MS)));
    let id = b.id.unwrap_or_else(|| ws.new_id());
    let issue = Issue {
        id,
        team_id: b.team_id,
        // Assigned by the engine.
        number: 0,
        title: clean_title(&b.title)?,
        description: LoroBytes(rich::snapshot(lines)?),
        state_id,
        priority: b.priority.unwrap_or(0),
        assignee_id: b.assignee_id,
        delegate_agent_id: b.delegate_agent_id,
        label_ids: b.label_ids,
        estimate: b.estimate,
        due_date: due,
        parent_id: b.parent_id,
        project_id: b.project_id,
        cycle_id: b.cycle_id,
        sort_key: new_place(&ws, b.team_id, b.parent_id),
        creator_id: ws.user_id(),
        created_at: now,
        archived_at: None,
    };
    let mut ops = vec![insert(&issue, id)];
    if let (Some(repeat), Some(anchor)) = (&b.repeat, due) {
        let series = ws.new_id();
        let rule = RecurringIssue {
            id: series,
            team_id: b.team_id,
            title: issue.title.clone(),
            description: rich::to_markdown(lines)?,
            priority: issue.priority,
            assignee_id: issue.assignee_id,
            label_ids: issue.label_ids.clone(),
            project_id: issue.project_id,
            estimate: issue.estimate,
            unit: repeat.unit,
            every: repeat.every,
            anchor,
            // This issue is the occurrence of that day.
            last_due: anchor,
            creator_id: issue.creator_id,
            created_at: now,
        };
        ops.push(insert(&rule, series));
    }
    let mut last: Option<String> = None;
    for title in titles {
        let child = ws.new_id();
        let sort_key = fracindex::between(last.as_deref(), None);
        last = Some(sort_key.clone());
        let sub_issue = Issue {
            id: child,
            team_id: b.team_id,
            number: 0,
            title,
            description: LoroBytes(rich::snapshot(&[])?),
            state_id: default_state(&ws, b.team_id)?,
            priority: 0,
            assignee_id: None,
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: Some(id),
            project_id: issue.project_id,
            cycle_id: None,
            sort_key,
            creator_id: issue.creator_id,
            created_at: now,
            archived_at: None,
        };
        ops.push(insert(&sub_issue, child));
    }
    ws.write(ops).await?;
    let row = present::find(&ws, &id.to_string())?;
    Ok(Json(Presenter::new(&ws).summary(row)))
}

fn insert<E: Entity>(row: &E, id: Uuid) -> Op {
    Op::Insert {
        model: E::META.kind,
        id,
        fields: row.to_fields(),
    }
}

/// Where a new issue stands in the manual order, as the desktop places it: first of its team,
/// or last among the sub-issues of its parent.
fn new_place(ws: &Workspace, team: Uuid, parent: Option<Uuid>) -> String {
    match parent {
        Some(parent) => {
            let last = ws
                .rows_of(ModelKind::Issue, "parent_id", parent)
                .map(|r| r.str("sort_key"))
                .max();
            fracindex::between(last, None)
        }
        None => {
            let first = ws
                .rows_of(ModelKind::Issue, "team_id", team)
                .map(|r| r.str("sort_key"))
                .min();
            fracindex::between(None, first)
        }
    }
}

/// The status a new issue starts in: the team's first "todo", else its first status.
fn default_state(ws: &Workspace, team: Uuid) -> ApiResult<Uuid> {
    ws.rows_of(ModelKind::WorkflowState, "team_id", team)
        .min_by_key(|s| (s.int("kind") != STATE_TODO, s.str("position")))
        .map(|s| s.id)
        .ok_or_else(|| ApiError::bad("team has no workflow states"))
}
