//! "To check": one queue of what waits for a person, oldest first: what agents may not do
//! without approval, and what waits in a team's triage (TRK-443).
//!
//! Owns: `GET /api/web/workspaces/{ws}/review`.
//! Not allowed: deciding anything (the approval and triage routes do), or a line about a row the
//! reader may not read.
use super::common::ErrorBody;
use super::issues::present::Presenter;
use super::issues::{Waiting, queued};
use super::workspace::Workspace;
use crate::ai::diff::ChangedField;
use crate::authz;
use crate::{error::*, state::AppState};
use axum::{Json, extract::Query};
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use sync_server::Scope;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Asked {
    /// Only what concerns this team.
    team: Option<Uuid>,
    /// List the issues put off too.
    #[serde(default)]
    snoozed: bool,
}

/// An approval waiting, as `GET /workspaces/{id}/ai` shows it.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct ReviewApproval {
    pub id: Uuid,
    pub why: String,
    pub tool: String,
    pub run_id: Option<Uuid>,
    pub summary: String,
    pub effect: String,
    pub rows: i64,
    pub requested_for: Uuid,
    pub requested_name: Option<String>,
    pub created_at: i64,
    pub expires_at: i64,
    /// What it is about is not the reader's to see: the summary says so.
    pub hidden: bool,
    /// The tool's arguments, to change before approving (`input` of the approval's decision).
    /// Absent when what they are about is not the reader's to see, or the sign-in cannot write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub input: Option<serde_json::Value>,
    /// Before and after of each field it would change, for `move_state`, `update_issue`,
    /// `comment` and `create_issue`. Absent for other tools, and when `input` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<Vec<ChangedField>>,
}

#[derive(Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReviewItem {
    /// Decided with `POST /api/web/workspaces/{ws}/ai/approvals/{id}`.
    Approval {
        at: i64,
        team_id: Option<Uuid>,
        approval: Box<ReviewApproval>,
    },
    /// Decided with the issue's triage route.
    Triage {
        at: i64,
        team_id: Uuid,
        waiting: Box<Waiting>,
    },
}

impl ReviewItem {
    fn at(&self) -> i64 {
        match self {
            ReviewItem::Approval { at, .. } | ReviewItem::Triage { at, .. } => *at,
        }
    }

    fn team(&self) -> Option<Uuid> {
        match self {
            ReviewItem::Approval { team_id, .. } => *team_id,
            ReviewItem::Triage { team_id, .. } => Some(*team_id),
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct TeamCount {
    pub id: Uuid,
    pub count: usize,
}

#[derive(Serialize, ToSchema)]
pub struct ReviewQueue {
    /// Oldest first.
    pub items: Vec<ReviewItem>,
    /// How many wait for each team that has any, whatever `team` asks for.
    pub teams: Vec<TeamCount>,
    /// How many are put off.
    pub snoozed: usize,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_review))
}

/// What waits for the reader to check.
#[utoipa::path(get, path = "/workspaces/{ws}/review", operation_id = "getReview",
    params(("ws" = Uuid, Path), Asked),
    responses((status = 200, body = ReviewQueue), (status = 404, body = ErrorBody)))]
async fn get_review(ws: Workspace, Query(q): Query<Asked>) -> ApiResult<Json<ReviewQueue>> {
    let mut items = approvals(&ws).await?;
    let mut counts = BTreeMap::new();
    let mut snoozed = 0;
    let presenter = Presenter::new(&ws);
    let teams = ws
        .rows(ModelKind::TeamTriage)
        .filter(|r| r.get("enabled") == Some(&Value::Bool(true)))
        .filter_map(|r| r.id_field("team_id"))
        .filter(|team| ws.row(ModelKind::Team, *team).is_some());
    for team in teams {
        for (issue, snoozed_until) in queued(&ws, team) {
            let asked = q.team.is_none_or(|t| t == team);
            if snoozed_until.is_some() {
                snoozed += usize::from(asked);
                if !q.snoozed {
                    continue;
                }
            } else {
                *counts.entry(team).or_insert(0) += 1;
            }
            if asked {
                items.push(ReviewItem::Triage {
                    at: issue.int("created_at"),
                    team_id: team,
                    waiting: Box::new(Waiting {
                        issue: presenter.summary(issue),
                        snoozed_until,
                    }),
                });
            }
        }
    }
    for item in &items {
        if let (ReviewItem::Approval { .. }, Some(team)) = (item, item.team()) {
            *counts.entry(team).or_insert(0) += 1;
        }
    }
    if q.team.is_some() {
        items.retain(|i| i.team() == q.team);
    }
    items.sort_by_key(ReviewItem::at);
    let teams = counts.into_iter();
    Ok(Json(ReviewQueue {
        items,
        teams: teams.map(|(id, count)| TeamCount { id, count }).collect(),
        snoozed,
    }))
}

/// The approvals waiting for the reader; a guest has none.
async fn approvals(ws: &Workspace) -> ApiResult<Vec<ReviewItem>> {
    if !authz::is_full_member(ws.role()) {
        return Ok(vec![]);
    }
    let st = ws.state();
    let ctx = st.ctx_for(&ws.auth, ws.id()).await?;
    let waiting = crate::ai::api::waiting_for(st, &ctx, authz::is_admin(ws.role())).await?;
    // Arguments are for whoever can decide with them.
    let decides = !ws.auth.is_api_token() && ws.auth.scopes.has(Scope::Write);
    waiting
        .into_iter()
        .map(|(shown, issue)| {
            let mut approval: ReviewApproval =
                serde_json::from_value(shown).map_err(ApiError::internal)?;
            approval.input = approval.input.filter(|_| decides);
            approval.diff = approval.diff.filter(|_| decides);
            let team_id = issue
                .and_then(|id| ws.row(ModelKind::Issue, id))
                .and_then(|i| i.id_field("team_id"));
            Ok(ReviewItem::Approval {
                at: approval.created_at,
                team_id,
                approval: Box::new(approval),
            })
        })
        .collect()
}
