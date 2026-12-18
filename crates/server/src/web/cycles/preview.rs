//! A team's cycle rule tried before it is saved: the cycles the Mac's daily job would create
//! today and the unfinished issues it would move, with the values being typed. Nothing is written.
//!
//! Whoever may change the rule may try it. The totals count every issue of the team; titles are
//! only of issues the caller may read, which an admin outside the team may not. A sub-team that
//! inherits cycles is answered with its parent's saved rule, as the job applies it.
//!
//! The job runs on an admin's Mac, on that admin's teams. With no admin in the team (and in its
//! parent, for inherited cycles), `mac_will_run` is false and nothing is planned.
//!
//! Cycle numbers are not told: the server gives them when the cycle is written.
//!
//! Owns: `POST …/teams/{team}/cycle-rule/preview`.
use super::super::common::ErrorBody;
use super::super::issues::dto::IssueLink;
use super::super::issues::present::link;
use super::super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{Json, extract::Path};
use model::cycle_plan::{Cyc, Rule};
use model::*;
use serde::{Deserialize, Serialize};
use sync_server::authz;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Most issues named for one destination.
const EXAMPLES: usize = 5;

#[derive(Deserialize)]
struct TeamPath {
    team: Uuid,
}

/// The values as typed.
#[derive(Deserialize, ToSchema)]
pub struct CycleRuleDraft {
    pub cadence_weeks: i64,
    pub auto_start: bool,
    pub cooldown_days: i64,
    pub rollover: bool,
}

/// Days counted since 1970, both ends included.
#[derive(Serialize, ToSchema)]
pub struct PlannedCycle {
    pub starts_on: i64,
    pub ends_on: i64,
}

/// The issues moved into one cycle.
#[derive(Serialize, ToSchema)]
pub struct CycleMoves {
    pub starts_on: i64,
    pub ends_on: i64,
    /// Every issue of the team this would move there.
    pub total: usize,
    /// Those of `total` the caller may not read.
    pub hidden: usize,
    /// The first few the caller may read, oldest first.
    pub examples: Vec<IssueLink>,
}

#[derive(Serialize, ToSchema)]
pub struct CycleRulePreview {
    /// False when no admin's Mac would run the rule for this team; the lists are then empty.
    pub mac_will_run: bool,
    pub new_cycles: Vec<PlannedCycle>,
    pub moves: Vec<CycleMoves>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(preview_cycle_rule))
}

fn moves_into(ws: &Workspace, cycle: &Cyc, issues: &[Uuid]) -> CycleMoves {
    let mut seen: Vec<&Row> = issues
        .iter()
        .filter_map(|&id| ws.row(ModelKind::Issue, id))
        .collect();
    seen.sort_by_key(|r| (r.int("created_at"), r.id));
    CycleMoves {
        starts_on: cycle.starts,
        ends_on: cycle.ends,
        total: issues.len(),
        hidden: issues.len() - seen.len(),
        examples: seen.iter().take(EXAMPLES).map(|r| link(ws, r)).collect(),
    }
}

/// What the Mac's daily job would do today if the rule were saved with these values.
#[utoipa::path(post, path = "/workspaces/{ws}/teams/{team}/cycle-rule/preview",
    operation_id = "previewCycleRule",
    params(("ws" = Uuid, Path), ("team" = Uuid, Path)),
    request_body = CycleRuleDraft,
    responses((status = 200, body = CycleRulePreview), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn preview_cycle_rule(
    ws: Workspace,
    Path(p): Path<TeamPath>,
    Json(b): Json<CycleRuleDraft>,
) -> ApiResult<Json<CycleRulePreview>> {
    let id = cycle_rule_id(p.team);
    let rule = CycleRule {
        id,
        team_id: p.team,
        cadence_weeks: b.cadence_weeks,
        auto_start: b.auto_start,
        cooldown_days: b.cooldown_days,
        rollover: b.rollover,
    };
    // The engine's own answer to "may this person save it", asked before anything is read.
    let row = Row::new(ModelKind::CycleRule, id, rule.to_fields());
    let groups = groups_for(ModelKind::CycleRule, ws.id(), id, &row.fields);
    authz::can_write(
        ws.principal(),
        authz::Kind::Update,
        ModelKind::CycleRule,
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
    let typed = Rule {
        team: p.team,
        cadence_weeks: b.cadence_weeks,
        auto_start: b.auto_start,
        cooldown_days: b.cooldown_days,
        rollover: b.rollover,
    };
    let engine = &ws.state().engine;
    let Some((due, cycles)) = engine.preview_cycles(ws.id(), p.team, typed).await? else {
        return Ok(Json(CycleRulePreview {
            mac_will_run: false,
            new_cycles: vec![],
            moves: vec![],
        }));
    };
    let mut targets: Vec<&Cyc> = cycles
        .iter()
        .filter(|c| due.moves.iter().any(|m| m.1 == c.id))
        .collect();
    targets.sort_by_key(|c| (c.starts, c.id));
    targets.dedup_by_key(|c| c.id);
    let moves = targets
        .into_iter()
        .map(|cycle| {
            let issues: Vec<Uuid> = due
                .moves
                .iter()
                .filter(|m| m.1 == cycle.id)
                .map(|m| m.0)
                .collect();
            moves_into(&ws, cycle, &issues)
        })
        .collect();
    Ok(Json(CycleRulePreview {
        mac_will_run: true,
        new_cycles: due
            .new_cycles
            .iter()
            .map(|c| PlannedCycle {
                starts_on: c.starts,
                ends_on: c.ends,
            })
            .collect(),
        moves,
    }))
}
