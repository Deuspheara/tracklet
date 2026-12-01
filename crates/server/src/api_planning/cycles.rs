//! Cycles in the public API: list, plan, change and delete them.
//!
//! Owns: `routes`, `cycle_id` (the cycle an issue write names).
//! Entry point: `routes` (merged by the parent).
use super::{context, find, format_day, live, parse_day};
use crate::api::{View, Ws, resolve_team, run, view};
use crate::api_doc::ErrorBody;
use crate::api_projects::valid_name;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch},
};
use model::*;
use protocol::Op;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;
/// Longest a cycle's description may be, in bytes.
const DESCRIPTION_MAX: usize = 10_000;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/cycles", get(cycles).post(create))
        .route("/api/v1/cycles/{id}", patch(update).delete(remove))
}

/// The cycle of `team` named by `wanted`: "current", a number, a name or an id.
pub(crate) fn cycle_id(v: &View, team: Uuid, wanted: &str, now_ms: i64) -> ApiResult<Uuid> {
    let today = now_ms / DAY_MS;
    let id = Uuid::parse_str(wanted).ok();
    let number = wanted.parse::<i64>().ok();
    v.of(ModelKind::Cycle)
        .filter(|c| c.id_field("team_id") == Some(team))
        .find(|c| {
            if wanted.eq_ignore_ascii_case("current") {
                return c.int("starts_at") <= today && today <= c.int("ends_at");
            }
            Some(c.id) == id
                || number == Some(c.int("number"))
                || c.str("name").eq_ignore_ascii_case(wanted)
        })
        .map(|c| c.id)
        .ok_or_else(|| ApiError::bad(format!("unknown cycle: {wanted}")))
}

fn cycle_json(v: &View, c: &Row, now_ms: i64) -> J {
    let today = now_ms / DAY_MS;
    let (starts, ends) = (c.int("starts_at"), c.int("ends_at"));
    let kinds: Vec<i64> = v
        .of(ModelKind::Issue)
        .filter(|i| i.id_field("cycle_id") == Some(c.id) && live(i))
        .map(|i| {
            i.id_field("state_id")
                .and_then(|s| v.get(ModelKind::WorkflowState, s))
                .map_or(STATE_TODO, |s| s.int("kind"))
        })
        .collect();
    let count = |kind| kinds.iter().filter(|k| **k == kind).count();
    let team = c
        .id_field("team_id")
        .and_then(|t| v.get(ModelKind::Team, t));
    let description = v
        .get(ModelKind::CycleNote, cycle_note_id(c.id))
        .map(|n| n.str("description"));
    json!({
        "id": c.id,
        "team": team.map(|t| t.str("key")),
        "number": c.int("number"),
        "name": c.str("name"),
        "description": description.unwrap_or(""),
        "starts": format_day(starts),
        "ends": format_day(ends),
        "current": starts <= today && today <= ends,
        "issues": kinds.len(),
        "started": count(STATE_STARTED),
        "done": count(STATE_DONE),
    })
}

/// The refreshed cycle after a change.
async fn reply(st: &AppState, ctx: &sync_server::AuthCtx, id: Uuid) -> ApiResult<Json<J>> {
    let v = view(st, ctx).await?;
    let c = v
        .get(ModelKind::Cycle, id)
        .ok_or_else(|| ApiError::internal("cycle not visible"))?;
    Ok(Json(cycle_json(&v, c, st.engine.clock.now_ms())))
}

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
struct CycleQuery {
    workspace: Option<Uuid>,
    team: Option<String>,
}

#[utoipa::path(
    get, path = "/api/v1/cycles", operation_id = "listCycles", tag = "cycles",
    params(CycleQuery),
    responses((status = 200, description = "`cycles`, by team and start.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team.", body = ErrorBody))
)]
async fn cycles(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<CycleQuery>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let team = match &q.team {
        Some(t) => Some(resolve_team(&v, t).ok_or_else(|| ApiError::not_found("team not found"))?),
        None => None,
    };
    let mut found: Vec<&Row> = v
        .of(ModelKind::Cycle)
        .filter(|c| team.is_none_or(|t| c.id_field("team_id") == Some(t)))
        .collect();
    found.sort_by_key(|c| (c.id_field("team_id"), c.int("starts_at")));
    let now = st.engine.clock.now_ms();
    let out: Vec<J> = found.iter().map(|c| cycle_json(&v, c, now)).collect();
    Ok(Json(json!({ "cycles": out })))
}

/// A cycle's last day is not before its first, and no two cycles of a team share a day.
fn check_dates(v: &View, team: Uuid, but: Option<Uuid>, starts: i64, ends: i64) -> ApiResult<()> {
    if ends < starts {
        return Err(ApiError::bad("a cycle ends after it starts"));
    }
    let overlaps = v.of(ModelKind::Cycle).any(|c| {
        c.id_field("team_id") == Some(team)
            && Some(c.id) != but
            && c.int("starts_at") <= ends
            && starts <= c.int("ends_at")
    });
    if overlaps {
        return Err(ApiError::bad("it overlaps another cycle of the team"));
    }
    Ok(())
}

/// The write that says what `cycle` is about.
fn describe(v: &View, team: Uuid, cycle: Uuid, text: &str) -> ApiResult<Op> {
    if text.len() > DESCRIPTION_MAX {
        return Err(ApiError::bad("a cycle description is at most 10000 bytes"));
    }
    let id = cycle_note_id(cycle);
    Ok(match v.get(ModelKind::CycleNote, id) {
        Some(_) => Op::Update {
            model: ModelKind::CycleNote,
            id,
            fields: Fields::from([("description".to_string(), Value::Str(text.into()))]),
        },
        None => Op::Insert {
            model: ModelKind::CycleNote,
            id,
            fields: CycleNote {
                id,
                team_id: team,
                cycle_id: cycle,
                description: text.into(),
            }
            .to_fields(),
        },
    })
}

#[derive(Deserialize, ToSchema)]
struct NewCycle {
    workspace: Option<Uuid>,
    team: String,
    name: Option<String>,
    /// What the cycle is about.
    description: Option<String>,
    /// `YYYY-MM-DD`, first and last day.
    starts: String,
    ends: String,
}

#[utoipa::path(
    post, path = "/api/v1/cycles", operation_id = "createCycle", tag = "cycles",
    request_body = NewCycle,
    responses((status = 200, description = "The new cycle.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, a bad date or an overlap with another cycle.", body = ErrorBody),
        (status = 404, description = "No such team.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewCycle>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let team = resolve_team(&v, &b.team).ok_or_else(|| ApiError::not_found("team not found"))?;
    let (starts, ends) = (parse_day(&b.starts)?, parse_day(&b.ends)?);
    check_dates(&v, team, None, starts, ends)?;
    let id = Uuid::now_v7();
    let cycle = Cycle {
        id,
        team_id: team,
        number: 0,
        name: match &b.name {
            Some(n) => valid_name(n)?,
            None => "Cycle".into(),
        },
        starts_at: starts,
        ends_at: ends,
    };
    let mut ops = vec![Op::Insert {
        model: ModelKind::Cycle,
        id,
        fields: cycle.to_fields(),
    }];
    if let Some(text) = &b.description {
        ops.push(describe(&v, team, id, text)?);
    }
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, id).await
}

#[derive(Deserialize, ToSchema)]
struct CyclePatch {
    workspace: Option<Uuid>,
    name: Option<String>,
    description: Option<String>,
    starts: Option<String>,
    ends: Option<String>,
}

#[utoipa::path(
    patch, path = "/api/v1/cycles/{id}", operation_id = "updateCycle", tag = "cycles",
    params(("id" = String, Path, description = "Cycle name or id.")),
    request_body = CyclePatch,
    responses((status = 200, description = "The changed cycle.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, a bad date, an overlap, or nothing to change.", body = ErrorBody),
        (status = 404, description = "No such cycle.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<CyclePatch>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let cycle = find(&v, ModelKind::Cycle, "name", &id, |_| true)?;
    let team = cycle.id_field("team_id").unwrap_or_default();
    let mut fields = Fields::new();
    if let Some(n) = &b.name {
        fields.insert("name".into(), Value::Str(valid_name(n)?));
    }
    if b.starts.is_some() || b.ends.is_some() {
        let day = |new: &Option<String>, field| match new {
            Some(text) => parse_day(text),
            None => Ok(cycle.int(field)),
        };
        let (starts, ends) = (day(&b.starts, "starts_at")?, day(&b.ends, "ends_at")?);
        check_dates(&v, team, Some(cycle.id), starts, ends)?;
        fields.insert("starts_at".into(), Value::Int(starts));
        fields.insert("ends_at".into(), Value::Int(ends));
    }
    let mut ops = vec![];
    if !fields.is_empty() {
        ops.push(Op::Update {
            model: ModelKind::Cycle,
            id: cycle.id,
            fields,
        });
    }
    if let Some(text) = &b.description {
        ops.push(describe(&v, team, cycle.id, text)?);
    }
    if ops.is_empty() {
        return Err(ApiError::bad("nothing to change"));
    }
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, cycle.id).await
}

/// Delete a cycle; its issues stay, outside any cycle.
#[utoipa::path(
    delete, path = "/api/v1/cycles/{id}", operation_id = "deleteCycle", tag = "cycles",
    params(("id" = String, Path, description = "Cycle name or id."), Ws),
    responses((status = 200, description = "The `deleted` cycle's id.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such cycle.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let cycle = find(&v, ModelKind::Cycle, "name", &id, |_| true)?.id;
    let op = Op::Delete {
        model: ModelKind::Cycle,
        id: cycle,
    };
    run(&st, &ctx, vec![op]).await?;
    Ok(Json(json!({ "deleted": cycle })))
}
