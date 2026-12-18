//! A recurring issue tried before it is relied on: the title, team, day of creation and due date
//! of the next one, for a rule saved or still being typed. Nothing is written.
//!
//! Whoever may change the rule may try it. The answer holds nothing but what was sent and dates.
//!
//! Owns: `POST …/teams/{team}/recurring/preview`.
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{Json, extract::Path};
use model::*;
use serde::{Deserialize, Serialize};
use sync_server::authz;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Deserialize)]
struct TeamPath {
    team: Uuid,
}

/// The rule's values; days are counted since 1970.
#[derive(Deserialize, ToSchema)]
pub struct RecurringDraft {
    pub title: String,
    /// 0 day, 1 week, 2 month, 3 year.
    pub unit: i64,
    pub every: i64,
    /// The first day of the series.
    pub anchor: i64,
    /// The due date of the latest issue of the series: `anchor` for a new one.
    pub last_due: i64,
}

#[derive(Serialize, ToSchema)]
pub struct NextRecurrence {
    pub team_id: Uuid,
    pub title: String,
    pub created_on: i64,
    pub due_on: i64,
}

#[derive(Serialize, ToSchema)]
pub struct RecurringPreview {
    /// Absent when the team has no status to file into.
    pub next: Option<NextRecurrence>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(preview_recurring))
}

/// What the rule would file next.
#[utoipa::path(post, path = "/workspaces/{ws}/teams/{team}/recurring/preview",
    operation_id = "previewRecurring",
    params(("ws" = Uuid, Path), ("team" = Uuid, Path)),
    request_body = RecurringDraft,
    responses((status = 200, body = RecurringPreview), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody)))]
async fn preview_recurring(
    ws: Workspace,
    Path(p): Path<TeamPath>,
    Json(b): Json<RecurringDraft>,
) -> ApiResult<Json<RecurringPreview>> {
    let rule = RecurringIssue {
        id: Uuid::nil(),
        team_id: p.team,
        title: b.title,
        description: String::new(),
        priority: 0,
        assignee_id: None,
        label_ids: vec![],
        project_id: None,
        estimate: None,
        unit: b.unit,
        every: b.every,
        anchor: b.anchor,
        last_due: b.last_due,
        creator_id: ws.user_id(),
        created_at: 0,
    };
    // The engine's own answer to "may this person change it", asked before anything is read.
    let row = Row::new(ModelKind::RecurringIssue, rule.id, rule.to_fields());
    let groups = groups_for(ModelKind::RecurringIssue, ws.id(), rule.id, &row.fields);
    authz::can_write(
        ws.principal(),
        authz::Kind::Update,
        ModelKind::RecurringIssue,
        Some(&row),
        Some(&row),
        &groups,
        &groups,
    )
    .map_err(|e| ApiError::forbidden(e.to_string()))?;
    if !ws
        .every_row()
        .entries(ModelKind::Team)
        .any(|e| e.row.id == p.team)
    {
        return Err(ApiError::not_found("team not found"));
    }
    if let Some(broken) = model::recurrence::broken_rule(ModelKind::RecurringIssue, &row.fields) {
        return Err(ApiError::bad(broken));
    }
    let next = ws.state().engine.preview_recurrence(ws.id(), &rule).await?;
    Ok(Json(RecurringPreview {
        next: next.map(|n| NextRecurrence {
            team_id: rule.team_id,
            title: rule.title,
            created_on: n.created_on,
            due_on: n.due_date,
        }),
    }))
}
