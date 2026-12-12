//! Projects with how far along they are.
//!
//! Owns: `GET /api/web/workspaces/{ws}/projects`.
use super::common::ErrorBody;
use super::issues::dto::Progress;
use super::issues::present::is_live;
use super::workspace::Workspace;
use crate::state::AppState;
use axum::Json;
use model::*;
use serde::Serialize;
use std::collections::HashMap;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    Backlog,
    Planned,
    InProgress,
    Completed,
    Canceled,
}

impl ProjectStatus {
    fn from_stored(state: i64) -> ProjectStatus {
        match state {
            1 => ProjectStatus::InProgress,
            2 => ProjectStatus::Completed,
            3 => ProjectStatus::Canceled,
            4 => ProjectStatus::Backlog,
            _ => ProjectStatus::Planned,
        }
    }
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    OnTrack,
    AtRisk,
    OffTrack,
}

#[derive(Serialize, ToSchema)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub summary: String,
    pub status: ProjectStatus,
    pub color: String,
    /// A Phosphor icon name; the default for the id when none was chosen.
    pub icon: String,
    pub lead_id: Option<Uuid>,
    /// Days since 1970-01-01.
    pub start_on: Option<i64>,
    pub target_on: Option<i64>,
    /// From the latest project update, when there is one.
    pub health: Option<Health>,
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    pub priority: i64,
    pub label_ids: Vec<Uuid>,
    pub team_ids: Vec<Uuid>,
    /// Issues, canceled ones aside.
    pub progress: Progress,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list_projects))
}

/// The projects of the workspace.
#[utoipa::path(get, path = "/workspaces/{ws}/projects", operation_id = "listProjects",
    params(("ws" = Uuid, Path)),
    responses((status = 200, body = Vec<Project>), (status = 401, body = ErrorBody)))]
async fn list_projects(ws: Workspace) -> Json<Vec<Project>> {
    let progress = progress(&ws);
    let mut projects: Vec<Project> = ws
        .rows(ModelKind::Project)
        .filter(|p| is_live(p))
        .map(|p| {
            let day = |field: &str| p.get(field).and_then(Value::as_int);
            let plan = ws.row(ModelKind::ProjectPlan, project_plan_id(p.id));
            Project {
                id: p.id,
                name: p.str("name").to_string(),
                summary: p.str("summary").to_string(),
                status: ProjectStatus::from_stored(p.int("state")),
                color: p.str("color").to_string(),
                icon: super::directory::icon_of(&ws, p.id),
                lead_id: p.id_field("lead_id"),
                start_on: day("start_date"),
                target_on: day("target_date"),
                health: health(&ws, p.id),
                priority: plan.map_or(0, |plan| plan.int("priority")),
                label_ids: plan.map_or_else(Vec::new, |plan| plan.ids("label_ids").to_vec()),
                team_ids: ws
                    .rows_of(ModelKind::ProjectTeam, "project_id", p.id)
                    .filter_map(|t| t.id_field("team_id"))
                    .collect(),
                progress: progress.get(&p.id).copied().unwrap_or_default(),
            }
        })
        .collect();
    projects.sort_by_cached_key(|p| (p.name.to_lowercase(), p.id));
    Json(projects)
}

fn progress(ws: &Workspace) -> HashMap<Uuid, Progress> {
    let mut progress: HashMap<Uuid, Progress> = HashMap::new();
    // Looked up once: there are a few states and many issues.
    let kinds: HashMap<Uuid, i64> = ws
        .rows(ModelKind::WorkflowState)
        .map(|s| (s.id, s.int("kind")))
        .collect();
    for issue in ws.rows(ModelKind::Issue).filter(|r| is_live(r)) {
        let Some(project) = issue.id_field("project_id") else {
            continue;
        };
        let state = issue.id_field("state_id");
        let kind = state.and_then(|s| kinds.get(&s).copied());
        let kind = kind.unwrap_or(STATE_BACKLOG);
        progress.entry(project).or_default().count(kind);
    }
    progress
}

fn health(ws: &Workspace, project: Uuid) -> Option<Health> {
    let latest = ws
        .rows_of(ModelKind::ProjectUpdate, "project_id", project)
        .max_by_key(|u| u.int("created_at"))?;
    Some(match latest.int("health") {
        1 => Health::AtRisk,
        2 => Health::OffTrack,
        _ => Health::OnTrack,
    })
}
