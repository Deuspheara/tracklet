//! What a team has put away: deleted issues (restorable for a while), archived issues,
//! projects and cycles.
//!
//! Owns: `GET /api/web/workspaces/{ws}/teams/{team}/archive`.
use super::common::ErrorBody;
use super::issues::dto::IssueLink;
use super::issues::present::{is_live, link};
use super::workspace::Workspace;
use crate::error::*;
use crate::state::AppState;
use axum::{Json, extract::Path};
use model::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct PutAwayIssue {
    pub issue: IssueLink,
    /// When it was deleted or archived.
    pub at: i64,
}

#[derive(Serialize, ToSchema)]
pub struct PutAway {
    pub id: Uuid,
    pub name: String,
    pub at: i64,
}

/// Each list newest first.
#[derive(Serialize, ToSchema)]
pub struct Archive {
    /// Gone for good this many days after being deleted.
    pub kept_days: i64,
    pub deleted: Vec<PutAwayIssue>,
    pub issues: Vec<PutAwayIssue>,
    pub projects: Vec<PutAway>,
    pub cycles: Vec<PutAway>,
}

#[derive(Deserialize)]
struct TeamPath {
    team: Uuid,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(team_archive))
}

/// What the team has deleted or archived.
#[utoipa::path(get, path = "/workspaces/{ws}/teams/{team}/archive", operation_id = "getArchive",
    params(("ws" = Uuid, Path), ("team" = Uuid, Path)),
    responses((status = 200, body = Archive), (status = 404, body = ErrorBody)))]
async fn team_archive(ws: Workspace, Path(p): Path<TeamPath>) -> ApiResult<Json<Archive>> {
    ws.row(ModelKind::Team, p.team)
        .ok_or_else(|| ApiError::not_found("team not found"))?;
    let mut deleted = vec![];
    let mut issues = vec![];
    for issue in ws.rows_of(ModelKind::Issue, "team_id", p.team) {
        let mark = ws.row(ModelKind::IssueTrash, issue_trash_id(issue.id));
        let entry = |at| PutAwayIssue {
            issue: link(&ws, issue),
            at,
        };
        if let Some(mark) = mark {
            deleted.push(entry(mark.int("deleted_at")));
        } else if !is_live(issue) {
            issues.push(entry(
                issue
                    .get("archived_at")
                    .and_then(Value::as_int)
                    .unwrap_or(0),
            ));
        }
    }
    // A project belongs to the teams it names; one that names none, to all of them.
    let projects = ws.rows(ModelKind::Project).filter_map(|project| {
        let at = project.get("archived_at").and_then(Value::as_int)?;
        let mut teams = ws
            .rows_of(ModelKind::ProjectTeam, "project_id", project.id)
            .filter_map(|t| t.id_field("team_id"))
            .peekable();
        (teams.peek().is_none() || teams.any(|t| t == p.team)).then(|| PutAway {
            id: project.id,
            name: project.str("name").to_string(),
            at,
        })
    });
    let cycles = ws
        .rows_of(ModelKind::Cycle, "team_id", p.team)
        .filter_map(|cycle| {
            let mark = ws.row(ModelKind::CycleArchive, cycle_archive_id(cycle.id))?;
            Some(PutAway {
                id: cycle.id,
                name: cycle.str("name").to_string(),
                at: mark.int("archived_at"),
            })
        });
    let (mut projects, mut cycles): (Vec<_>, Vec<_>) = (projects.collect(), cycles.collect());
    deleted.sort_by_key(|e| -e.at);
    issues.sort_by_key(|e| -e.at);
    projects.sort_by_key(|e| -e.at);
    cycles.sort_by_key(|e| -e.at);
    Ok(Json(Archive {
        kept_days: TRASH_DAYS,
        deleted,
        issues,
        projects,
        cycles,
    }))
}
