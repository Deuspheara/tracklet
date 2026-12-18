//! A team's rule of automatic closing and archiving, tried before it is saved: how many issues
//! it would close and archive with the values being typed, and a few of them. Nothing is written.
//!
//! Whoever may change the rule may try it. The totals count every issue of the team; titles are
//! only of issues the caller may read, which an admin outside the team may not.
//!
//! Owns: `POST …/teams/{team}/automation/preview`.
use super::common::ErrorBody;
use super::issues::dto::IssueLink;
use super::issues::present::link;
use super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{Json, extract::Path};
use model::*;
use serde::{Deserialize, Serialize};
use sync_server::authz;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Most issues named for one effect.
const EXAMPLES: usize = 5;

#[derive(Deserialize)]
struct TeamPath {
    team: Uuid,
}

/// The values as typed; 0 turns that part off.
#[derive(Deserialize, ToSchema)]
pub struct AutomationDraft {
    pub close_after_days: i64,
    pub archive_after_days: i64,
}

#[derive(Serialize, ToSchema)]
pub struct AutomationEffect {
    /// Every issue of the team this would change.
    pub total: usize,
    /// Those of `total` the caller may not read.
    pub hidden: usize,
    /// The first few the caller may read, oldest first.
    pub examples: Vec<IssueLink>,
}

#[derive(Serialize, ToSchema)]
pub struct AutomationPreview {
    pub close: AutomationEffect,
    pub archive: AutomationEffect,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(preview_automation))
}

fn effect(ws: &Workspace, issues: &[Uuid]) -> AutomationEffect {
    let mut seen: Vec<&Row> = issues
        .iter()
        .filter_map(|&id| ws.row(ModelKind::Issue, id))
        .collect();
    seen.sort_by_key(|r| (r.int("created_at"), r.id));
    AutomationEffect {
        total: issues.len(),
        hidden: issues.len() - seen.len(),
        examples: seen.iter().take(EXAMPLES).map(|r| link(ws, r)).collect(),
    }
}

/// What the rule would do if it were saved with these values.
#[utoipa::path(post, path = "/workspaces/{ws}/teams/{team}/automation/preview",
    operation_id = "previewAutomation",
    params(("ws" = Uuid, Path), ("team" = Uuid, Path)),
    request_body = AutomationDraft,
    responses((status = 200, body = AutomationPreview), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn preview_automation(
    ws: Workspace,
    Path(p): Path<TeamPath>,
    Json(b): Json<AutomationDraft>,
) -> ApiResult<Json<AutomationPreview>> {
    let id = team_automation_id(p.team);
    let rule = TeamAutomation {
        id,
        team_id: p.team,
        close_after_days: b.close_after_days,
        archive_after_days: b.archive_after_days,
    };
    // The engine's own answer to "may this person save it", asked before anything is read.
    let row = Row::new(ModelKind::TeamAutomation, id, rule.to_fields());
    let groups = groups_for(ModelKind::TeamAutomation, ws.id(), id, &row.fields);
    authz::can_write(
        ws.principal(),
        authz::Kind::Update,
        ModelKind::TeamAutomation,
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
    let found = ws.state().engine.preview_automation(ws.id(), &rule).await?;
    Ok(Json(AutomationPreview {
        close: effect(&ws, &found.close),
        archive: effect(&ws, &found.archive),
    }))
}
