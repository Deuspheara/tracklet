//! The cycles of a team with how far along each is.
//!
//! Owns: `GET /api/web/workspaces/{ws}/cycles`; in `actions`, starting a cycle early and rolling
//! its unfinished issues over; in `preview`, trying a team's cycle rule.
mod actions;
mod preview;

use super::common::ErrorBody;
use super::issues::dto::Progress;
use super::issues::present::{is_live, state_of};
use super::workspace::Workspace;
use crate::state::AppState;
use axum::{Json, extract::Query};
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct Cycle {
    pub id: Uuid,
    pub team_id: Uuid,
    pub number: i64,
    pub name: String,
    /// What the cycle is for; empty when unsaid.
    pub description: String,
    /// Days since 1970-01-01, both included.
    pub starts_on: i64,
    pub ends_on: i64,
    /// Issues, canceled ones aside.
    pub progress: Progress,
    /// Issues being worked on.
    pub started: u32,
    /// The estimates of those issues, summed.
    pub points: Progress,
}

#[derive(Clone, Copy, Default)]
struct Counted {
    progress: Progress,
    points: Progress,
    started: u32,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CycleParams {
    pub team: Uuid,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_cycles))
        .routes(routes!(actions::start_cycle))
        .routes(routes!(actions::roll_over_cycle))
        .merge(preview::routes())
}

/// The cycles of a team that are not archived, oldest first.
#[utoipa::path(get, path = "/workspaces/{ws}/cycles", operation_id = "listCycles",
    params(("ws" = Uuid, Path), CycleParams),
    responses((status = 200, body = Vec<Cycle>), (status = 401, body = ErrorBody)))]
async fn list_cycles(ws: Workspace, Query(q): Query<CycleParams>) -> Json<Vec<Cycle>> {
    let mut counted: HashMap<Uuid, Counted> = HashMap::new();
    for issue in ws
        .rows_of(ModelKind::Issue, "team_id", q.team)
        .filter(|r| is_live(r))
    {
        let Some(cycle) = issue.id_field("cycle_id") else {
            continue;
        };
        let kind = state_of(&ws, issue).map_or(STATE_BACKLOG, |s| s.int("kind"));
        let seen = counted.entry(cycle).or_default();
        seen.progress.count(kind);
        let estimate = issue.get("estimate").and_then(Value::as_int).unwrap_or(0);
        seen.points.add(kind, u32::try_from(estimate).unwrap_or(0));
        seen.started += u32::from(kind == STATE_STARTED);
    }
    let mut cycles: Vec<Cycle> = ws
        .rows_of(ModelKind::Cycle, "team_id", q.team)
        .filter(|c| {
            ws.row(ModelKind::CycleArchive, cycle_archive_id(c.id))
                .is_none()
        })
        .map(|c| {
            let Counted {
                progress,
                points,
                started,
            } = counted.get(&c.id).copied().unwrap_or_default();
            Cycle {
                id: c.id,
                team_id: q.team,
                number: c.int("number"),
                name: c.str("name").to_string(),
                description: ws
                    .row(ModelKind::CycleNote, cycle_note_id(c.id))
                    .map(|n| n.str("description").to_string())
                    .unwrap_or_default(),
                starts_on: c.int("starts_at"),
                ends_on: c.int("ends_at"),
                progress,
                started,
                points,
            }
        })
        .collect();
    cycles.sort_by_key(|c| (c.number, c.id));
    Json(cycles)
}
