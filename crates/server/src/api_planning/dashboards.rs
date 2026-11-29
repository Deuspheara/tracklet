//! Dashboards in the public API: named sets of charts the whole workspace sees. A chart is
//! asked for with names; it is stored as the tiles the desktop and the browser app draw.
//!
//! Owns: `routes`. Entry point: `routes` (merged by the parent).
use super::{context, find, live, word};
use crate::api::{View, Ws, resolve_team, run, view};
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
use sync_server::AuthCtx;
use uuid::Uuid;

const KINDS: [&str; 3] = ["columns", "trend", "number"];
const MEASURES: [&str; 4] = ["count", "estimate", "lead_time", "cycle_time"];
const DIMENSIONS: [&str; 7] = [
    "status", "assignee", "priority", "label", "project", "cycle", "team",
];

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/dashboards", get(dashboards).post(create))
        .route("/api/v1/dashboards/{id}", patch(update).delete(remove))
}

/// One chart as asked for. At most one of `team`, `project` and `view` narrows it.
#[derive(Deserialize, Default)]
struct Tile {
    kind: Option<String>,
    measure: Option<String>,
    slice: Option<String>,
    segment: Option<String>,
    team: Option<String>,
    project: Option<String>,
    view: Option<String>,
}

/// The stored form of a chart.
fn stored(v: &View, t: &Tile) -> ApiResult<J> {
    let one = |asked: &Option<String>, words: &[&str], or: usize, what: &str| {
        asked
            .as_deref()
            .map_or(Ok(or as i64), |a| word(words, a, what))
            .map(|at| words[at as usize].to_string())
    };
    let scope = match (&t.team, &t.project, &t.view) {
        (None, None, None) => json!("all"),
        (Some(team), None, None) => json!({ "team": resolve_team(v, team)
            .ok_or_else(|| ApiError::not_found(format!("unknown team: {team}")))? }),
        (None, Some(p), None) => {
            json!({ "project": find(v, ModelKind::Project, "name", p, live)?.id })
        }
        (None, None, Some(name)) => {
            // Everyone sees a dashboard, so a chart of a private view would be empty for them.
            let found = find(v, ModelKind::View, "name", name, |_| true)?;
            if found.get("shared") != Some(&Value::Bool(true)) {
                return Err(ApiError::bad("a chart needs a shared view"));
            }
            json!({ "view": found.id })
        }
        _ => {
            return Err(ApiError::bad(
                "a chart takes one of team, project or view, or none of them",
            ));
        }
    };
    let segment = match &t.segment {
        Some(s) if !s.eq_ignore_ascii_case("none") => {
            json!(DIMENSIONS[word(&DIMENSIONS, s, "segment")? as usize])
        }
        _ => J::Null,
    };
    Ok(json!({
        "kind": one(&t.kind, &KINDS, 0, "kind")?,
        "scope": scope,
        "measure": one(&t.measure, &MEASURES, 0, "measure")?,
        "slice": one(&t.slice, &DIMENSIONS, 0, "slice")?,
        "segment": segment,
    }))
}

/// A stored chart with the ids of its scope said as names.
fn shown(v: &View, tile: &J) -> J {
    let mut out = json!({
        "kind": tile["kind"],
        "measure": tile["measure"],
        "slice": tile["slice"],
    });
    if !tile["segment"].is_null() {
        out["segment"] = tile["segment"].clone();
    }
    for (key, kind, label) in [
        ("team", ModelKind::Team, "key"),
        ("project", ModelKind::Project, "name"),
        ("view", ModelKind::View, "name"),
    ] {
        if let Some(id) = tile["scope"][key].as_str() {
            let name = Uuid::parse_str(id).ok().and_then(|id| v.get(kind, id));
            out[key] = json!(name.map_or(id, |r| r.str(label)));
        }
    }
    out
}

fn tiles_of(row: &Row) -> Vec<J> {
    serde_json::from_str(row.str("tiles")).unwrap_or_default()
}

fn dashboard_json(v: &View, row: &Row) -> J {
    let creator = row
        .id_field("creator_id")
        .and_then(|c| v.get(ModelKind::User, c));
    json!({
        "id": row.id,
        "name": row.str("name"),
        "creator": creator.map(|c| c.str("name")),
        "tiles": tiles_of(row).iter().map(|t| shown(v, t)).collect::<Vec<_>>(),
    })
}

/// The text to store for the charts asked for.
fn tiles_text(v: &View, tiles: &[Tile]) -> ApiResult<String> {
    let tiles = tiles
        .iter()
        .map(|t| stored(v, t))
        .collect::<ApiResult<Vec<J>>>()?;
    Ok(J::Array(tiles).to_string())
}

/// What a dashboard made without saying starts with, as in the apps.
fn starting_tiles() -> Vec<Tile> {
    let by = |slice: &str| Tile {
        slice: Some(slice.into()),
        ..Tile::default()
    };
    vec![
        Tile::default(),
        Tile {
            kind: Some("trend".into()),
            ..Tile::default()
        },
        Tile {
            segment: Some("status".into()),
            ..by("assignee")
        },
        by("priority"),
    ]
}

async fn reply(st: &AppState, ctx: &AuthCtx, id: Uuid) -> ApiResult<Json<J>> {
    let v = view(st, ctx).await?;
    let row = v
        .get(ModelKind::Dashboard, id)
        .ok_or_else(|| ApiError::internal("dashboard not visible"))?;
    Ok(Json(dashboard_json(&v, row)))
}

async fn dashboards(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let mut found: Vec<&Row> = v.of(ModelKind::Dashboard).collect();
    found.sort_by_key(|r| (r.str("name").to_lowercase(), r.id));
    let out: Vec<J> = found.iter().map(|r| dashboard_json(&v, r)).collect();
    Ok(Json(json!({ "dashboards": out })))
}

#[derive(Deserialize)]
struct Asked {
    workspace: Option<Uuid>,
    name: Option<String>,
    tiles: Option<Vec<Tile>>,
}

async fn create(State(st): State<AppState>, a: Authed, Json(b): Json<Asked>) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let id = Uuid::now_v7();
    let row = Dashboard {
        id,
        name: valid_name(b.name.as_deref().unwrap_or(""))?,
        tiles: tiles_text(&v, &b.tiles.unwrap_or_else(starting_tiles))?,
        creator_id: ctx.user_id,
        created_at: st.engine.clock.now_ms(),
    };
    let op = Op::Insert {
        model: ModelKind::Dashboard,
        id,
        fields: row.to_fields(),
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, id).await
}

async fn update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<Asked>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let id = find(&v, ModelKind::Dashboard, "name", &id, |_| true)?.id;
    let mut fields = Fields::new();
    if let Some(name) = &b.name {
        fields.insert("name".into(), Value::Str(valid_name(name)?));
    }
    if let Some(tiles) = &b.tiles {
        fields.insert("tiles".into(), Value::Str(tiles_text(&v, tiles)?));
    }
    if fields.is_empty() {
        return Err(ApiError::bad("nothing to change"));
    }
    let op = Op::Update {
        model: ModelKind::Dashboard,
        id,
        fields,
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, id).await
}

async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let id = find(&v, ModelKind::Dashboard, "name", &id, |_| true)?.id;
    let op = Op::Delete {
        model: ModelKind::Dashboard,
        id,
    };
    run(&st, &ctx, vec![op]).await?;
    Ok(Json(json!({ "deleted": id })))
}
