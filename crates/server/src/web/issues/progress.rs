//! How a cycle or a project has gone, day by day: how much was in it, how much had been
//! started and how much was done.
//!
//! The days work was started and finished come from each issue's history and current status.
//! Owns: `GET /api/web/workspaces/{ws}/progress`.
use super::history;
use super::present::is_live;
use super::select::DAY_MS;
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Query};
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Most days answered; a longer history keeps its latest.
const DAYS_MAX: i64 = 400;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProgressParams {
    /// One of these two.
    pub cycle: Option<Uuid>,
    pub project: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Day {
    /// Counted since 1970-01-01.
    pub day: i64,
    /// Issues in it, canceled ones aside.
    pub scope: usize,
    /// Of those, started or done.
    pub started: usize,
    pub completed: usize,
}

#[derive(Serialize, ToSchema)]
pub struct History {
    /// The first and last day of the period, which may lie ahead.
    pub starts_on: i64,
    pub ends_on: i64,
    /// Up to today, oldest first.
    pub days: Vec<Day>,
}

/// When an issue joined, was started and was finished, as days.
struct Course {
    joined: i64,
    started: Option<i64>,
    completed: Option<i64>,
}

/// The day-by-day course of a cycle or a project.
#[utoipa::path(get, path = "/workspaces/{ws}/progress", operation_id = "getProgress",
    params(("ws" = Uuid, Path), ProgressParams),
    responses((status = 200, body = History), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn progress(ws: Workspace, Query(q): Query<ProgressParams>) -> ApiResult<Json<History>> {
    let today = ws.now_ms().div_euclid(DAY_MS);
    let (field, id, span) = match (q.cycle, q.project) {
        (Some(id), None) => {
            let cycle = ws
                .row(ModelKind::Cycle, id)
                .ok_or_else(|| ApiError::not_found("cycle not found"))?;
            let span = (cycle.int("starts_at"), cycle.int("ends_at"));
            ("cycle_id", id, (Some(span.0), Some(span.1)))
        }
        (None, Some(id)) => {
            let project = ws
                .row(ModelKind::Project, id)
                .ok_or_else(|| ApiError::not_found("project not found"))?;
            let day = |name: &str| project.get(name).and_then(Value::as_int);
            ("project_id", id, (day("start_date"), day("target_date")))
        }
        _ => return Err(ApiError::bad("name a cycle or a project")),
    };
    let courses = courses(&ws, field, id);
    let first_joined = courses.iter().map(|c| c.joined).min().unwrap_or(today);
    let starts_on = span.0.unwrap_or(first_joined);
    let ends_on = span.1.unwrap_or(today).max(starts_on);
    let last = today.min(ends_on);
    let first = starts_on.max(last - DAYS_MAX + 1);
    let by = |day: Option<i64>, now: i64| day.is_some_and(|d| d <= now);
    let days = (first..=last)
        .map(|day| {
            let in_it = || courses.iter().filter(|c| c.joined <= day);
            Day {
                day,
                scope: in_it().count(),
                started: in_it().filter(|c| by(c.started, day)).count(),
                completed: in_it().filter(|c| by(c.completed, day)).count(),
            }
        })
        .collect();
    Ok(Json(History {
        starts_on,
        ends_on,
        days,
    }))
}

fn courses(ws: &Workspace, field: &'static str, id: Uuid) -> Vec<Course> {
    let day = |ms: i64| ms.div_euclid(DAY_MS);
    let times = ws.issue_times();
    let started = history::first_started(ws);
    // The last time each issue was put in.
    let mut moved: HashMap<Uuid, i64> = HashMap::new();
    let target = id.to_string();
    for change in ws.rows(ModelKind::IssueHistory) {
        if change.str("field") == field
            && change.get("to_value").and_then(Value::as_str) == Some(target.as_str())
            && let Some(issue) = change.id_field("issue_id")
        {
            let at = moved.entry(issue).or_default();
            *at = (*at).max(change.int("created_at"));
        }
    }
    ws.rows_of(ModelKind::Issue, field, id)
        .filter(|issue| is_live(issue))
        .filter_map(|issue| {
            let state = ws.row(ModelKind::WorkflowState, issue.id_field("state_id")?)?;
            let kind = state.int("kind");
            if kind == STATE_CANCELED {
                return None;
            }
            let created = issue.int("created_at");
            let since = times.since.get(&issue.id).copied().unwrap_or(created);
            let completed = (kind == STATE_DONE).then(|| day(since));
            let begun = started
                .get(&issue.id)
                .copied()
                .or_else(|| (kind == STATE_STARTED).then_some(since))
                .map(day)
                // Work in progress again is not counted twice; finished work was started.
                .or(completed)
                .filter(|_| kind == STATE_STARTED || kind == STATE_DONE);
            Some(Course {
                joined: day(moved
                    .get(&issue.id)
                    .copied()
                    .unwrap_or(created)
                    .max(created)),
                started: begun,
                completed,
            })
        })
        .collect()
}
