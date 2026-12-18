//! What can be done to a cycle beyond editing its row: starting it early and moving what is left
//! of it into the next one. Both change several rows at once, so the server does them.
//!
//! Owns: `POST …/cycles/{cycle}/start` and `…/rollover`.
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::issues::present::{is_live, state_of};
use crate::web::issues::writers_date;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct CyclePath {
    cycle: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct CycleStart {
    /// The caller's date, in days since 1970-01-01.
    pub today: i64,
}

#[derive(Serialize, ToSchema)]
pub struct RolledOver {
    /// The cycle the issues are in now.
    pub cycle_id: Uuid,
    pub name: String,
    pub moved: u32,
}

fn cycle_row(ws: &Workspace, id: Uuid) -> ApiResult<Row> {
    ws.row(ModelKind::Cycle, id)
        .cloned()
        .ok_or_else(|| ApiError::not_found("cycle not found"))
}

fn date(id: Uuid, field: &str, day: i64) -> Op {
    Op::Update {
        model: ModelKind::Cycle,
        id,
        fields: Fields::from([(field.to_string(), Value::Int(day))]),
    }
}

/// Start an upcoming cycle today; the one running ends yesterday.
#[utoipa::path(post, path = "/workspaces/{ws}/cycles/{cycle}/start", operation_id = "startCycle",
    params(("ws" = Uuid, Path), ("cycle" = Uuid, Path)),
    request_body = CycleStart,
    responses((status = 204), (status = 404, body = ErrorBody), (status = 400, body = ErrorBody)))]
pub async fn start_cycle(
    mut ws: Workspace,
    Path(p): Path<CyclePath>,
    Json(b): Json<CycleStart>,
) -> ApiResult<axum::http::StatusCode> {
    let next = cycle_row(&ws, p.cycle)?;
    let today = writers_date(ws.now_ms(), b.today)?;
    if next.int("starts_at") <= today {
        return Err(ApiError::bad("this cycle has already started"));
    }
    let team = next
        .id_field("team_id")
        .ok_or_else(|| ApiError::not_found("cycle not found"))?;
    let running = ws
        .rows_of(ModelKind::Cycle, "team_id", team)
        .find(|c| c.int("starts_at") <= today && today <= c.int("ends_at"));
    if running.is_some_and(|c| c.int("starts_at") == today) {
        return Err(ApiError::bad(
            "the current cycle started today: it can be ended from tomorrow",
        ));
    }
    let mut ops: Vec<Op> = running
        .map(|c| date(c.id, "ends_at", today - 1))
        .into_iter()
        .collect();
    ops.push(date(next.id, "starts_at", today));
    ws.write(ops).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// Move the unfinished issues of a cycle into the one that follows, creating it if there is none.
#[utoipa::path(post, path = "/workspaces/{ws}/cycles/{cycle}/rollover", operation_id = "rollOverCycle",
    params(("ws" = Uuid, Path), ("cycle" = Uuid, Path)),
    responses((status = 200, body = RolledOver), (status = 404, body = ErrorBody), (status = 400, body = ErrorBody)))]
pub async fn roll_over_cycle(
    mut ws: Workspace,
    Path(p): Path<CyclePath>,
) -> ApiResult<Json<RolledOver>> {
    let from = cycle_row(&ws, p.cycle)?;
    let team = from
        .id_field("team_id")
        .ok_or_else(|| ApiError::not_found("cycle not found"))?;
    let unfinished: Vec<Uuid> = ws
        .rows_of(ModelKind::Issue, "cycle_id", from.id)
        .filter(|r| is_live(r))
        .filter(|r| state_of(&ws, r).is_none_or(|s| s.int("kind") < STATE_DONE))
        .map(|r| r.id)
        .collect();
    if unfinished.is_empty() {
        return Err(ApiError::bad("nothing to roll over"));
    }
    let (starts, ends, number) = (
        from.int("starts_at"),
        from.int("ends_at"),
        from.int("number"),
    );
    let following = ws
        .rows_of(ModelKind::Cycle, "team_id", team)
        .filter(|c| c.int("starts_at") > ends)
        .min_by_key(|c| c.int("starts_at"))
        .map(|c| (c.id, c.str("name").to_string()));
    let mut ops = vec![];
    let (to, name) = match following {
        Some(next) => next,
        None => {
            // As long as the one it follows, from the day after.
            let next = Cycle {
                id: cycle_id(team, number + 1),
                team_id: team,
                number: number + 1,
                name: format!("Cycle {}", number + 1),
                starts_at: ends + 1,
                ends_at: ends + 1 + (ends - starts),
            };
            let made = (next.id, next.name.clone());
            ops.push(Op::Insert {
                model: ModelKind::Cycle,
                id: next.id,
                fields: next.to_fields(),
            });
            made
        }
    };
    ops.extend(unfinished.iter().map(|id| Op::Update {
        model: ModelKind::Issue,
        id: *id,
        fields: Fields::from([("cycle_id".to_string(), Value::Id(to))]),
    }));
    ws.write(ops).await?;
    Ok(Json(RolledOver {
        cycle_id: to,
        name,
        moved: unfinished.len() as u32,
    }))
}
