//! Making an issue that exists repeat: the series copies it and files the next ones.
//!
//! Owns: `POST …/issues/{issue}/repeat`.
use super::create::Repeat;
use super::detail::{IssuePath, detail};
use super::dto::IssueDetail;
use super::present;
use super::select::writers_date;
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::rich;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use protocol::Op;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct StartRepeating {
    #[serde(flatten)]
    pub schedule: Repeat,
    /// The caller's date, in days since 1970-01-01.
    pub today: i64,
}

/// Repeat an issue. The series counts from its due date; without one still ahead, from the next
/// date of the schedule, which becomes the due date.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/repeat", operation_id = "repeatIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = StartRepeating,
    responses((status = 200, body = IssueDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn repeat_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<StartRepeating>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?;
    let id = issue.id;
    // A schedule copies the issue's text into the next ones.
    if ws.hides(ModelKind::Issue, id) {
        return Err(ApiError(
            axum::http::StatusCode::CONFLICT,
            "unblock the person who made this issue before repeating it".into(),
        ));
    }
    let team_id = issue
        .id_field("team_id")
        .ok_or_else(|| ApiError::not_found("issue not found"))?;
    let today = writers_date(ws.now_ms(), b.today)?;
    let Repeat { unit, every } = b.schedule;
    let held = issue.get("due_date").and_then(Value::as_int);
    let due = held
        .filter(|day| *day >= today)
        .unwrap_or_else(|| recurrence::next_occurrence(today, unit, every, today));
    let lines = rich::read(present::stored(issue, "description"));
    let rule = RecurringIssue {
        id: Uuid::now_v7(),
        team_id,
        title: issue.str("title").to_string(),
        description: rich::to_markdown(&lines)?,
        priority: issue.int("priority"),
        assignee_id: issue.id_field("assignee_id"),
        label_ids: issue.ids("label_ids").to_vec(),
        project_id: issue.id_field("project_id"),
        estimate: issue.get("estimate").and_then(Value::as_int),
        unit,
        every,
        anchor: due,
        // This issue is the occurrence of that day.
        last_due: due,
        creator_id: ws.user_id(),
        created_at: ws.now_ms(),
    };
    // The engine refuses a schedule out of range, so nothing is written for one.
    let mut ops = vec![Op::Insert {
        model: ModelKind::RecurringIssue,
        id: rule.id,
        fields: rule.to_fields(),
    }];
    if held != Some(due) {
        ops.push(Op::Update {
            model: ModelKind::Issue,
            id,
            fields: Fields::from([("due_date".to_string(), Value::Int(due))]),
        });
    }
    ws.write(ops).await?;
    let row = present::find(&ws, &id.to_string())?;
    Ok(Json(detail(&ws, row).await))
}
