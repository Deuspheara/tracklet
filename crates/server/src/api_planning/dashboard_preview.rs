//! Before a dashboard is saved: what its charts can be made of, and their figures. Nothing is
//! written here.
//!
//! Owns: `routes`. Entry point: `routes` (merged by the parent). Depends on: `dashboards` for
//! what a chart may ask, the browser app's insights for the figures.
use super::dashboards::{DIMENSIONS, KINDS, MEASURES, Tile, starting_tiles, stored};
use super::{context, live};
use crate::api::{View, Ws};
use crate::api_doc::ErrorBody;
use crate::web::Workspace;
use crate::web::issues::{InsightParams, Insights, ListParams, figures};
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{get, post},
};
use model::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::ToSchema;
use uuid::Uuid;

/// Most charts one preview computes: each reads the issues once.
const MOST_CHARTS: usize = 8;

pub(super) fn routes() -> Router<AppState> {
    // Not under `/dashboards/`: a dashboard is named there, and may be called anything.
    Router::new()
        .route("/api/v1/dashboard-options", get(options))
        .route("/api/v1/dashboard-preview", post(preview))
}

#[utoipa::path(
    get, path = "/api/v1/dashboard-options", operation_id = "getDashboardOptions",
    tag = "dashboards", params(Ws),
    responses((status = 200, description = "The `kinds`, `measures` and `slices` a chart may use, and the `teams`, `projects` and shared `views` the caller may narrow one to.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn options(State(st): State<AppState>, a: Authed, Query(q): Query<Ws>) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let named = |kind: ModelKind, field: &str, keep: fn(&Row) -> bool| {
        let mut names: Vec<&str> = v
            .of(kind)
            .filter(|r| keep(r))
            .map(|r| r.str(field))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    };
    Ok(Json(json!({
        "kinds": KINDS,
        "measures": MEASURES,
        "slices": DIMENSIONS,
        "teams": named(ModelKind::Team, "key", live),
        "projects": named(ModelKind::Project, "name", live),
        "views": named(ModelKind::View, "name", |r| {
            r.get("shared") == Some(&Value::Bool(true))
        }),
        "charts_per_preview": MOST_CHARTS,
    })))
}

#[derive(Deserialize, ToSchema)]
#[schema(as = DashboardPreviewFields)]
struct Asked {
    workspace: Option<Uuid>,
    /// Absent: the charts a new dashboard starts with.
    tiles: Option<Vec<Tile>>,
    /// The reader's date, as days since 1970-01-01.
    today: Option<i64>,
}

#[utoipa::path(
    post, path = "/api/v1/dashboard-preview", operation_id = "previewDashboard",
    tag = "dashboards", request_body = Asked,
    responses((status = 200, description = "For each chart, in order: the `tile` as it would be stored and its `figures`, over what the caller may read. Nothing is saved.", body = Object),
        (status = 400, description = "A missing workspace, a value not understood, or no or too many charts.", body = ErrorBody),
        (status = 404, description = "No such team, project or view for a chart.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema.", body = ErrorBody))
)]
async fn preview(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<Asked>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let asked = b.tiles.unwrap_or_else(starting_tiles);
    if asked.is_empty() || asked.len() > MOST_CHARTS {
        return Err(ApiError::bad(format!(
            "a preview takes 1 to {MOST_CHARTS} charts"
        )));
    }
    let tiles = asked
        .iter()
        .map(|t| stored(&v, t))
        .collect::<ApiResult<Vec<J>>>()?;
    let ws = Workspace::open(st.clone(), a, ctx.workspace_id).await?;
    let today = b.today;
    let tiles = tiles
        .into_iter()
        .map(|tile| {
            let figures = counted(&v, &ws, &tile, today)?;
            Ok(json!({ "tile": tile, "figures": figures }))
        })
        .collect::<ApiResult<Vec<J>>>()?;
    Ok(Json(json!({ "tiles": tiles })))
}

/// The figures of a stored chart, asked for as the browser app asks for them.
fn counted(v: &View, ws: &Workspace, tile: &J, today: Option<i64>) -> ApiResult<Insights> {
    let id = |of: &str| {
        tile["scope"][of]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
    };
    let mut params = ListParams {
        team: id("team"),
        project: id("project"),
        today,
        ..ListParams::default()
    };
    if let Some(view) = id("view").and_then(|id| v.get(ModelKind::View, id)) {
        params.team = view.id_field("team_id");
        params.filter = Some(view.str("filter").to_string()).filter(|f| !f.is_empty());
    }
    // Columns alone are stacked, and only by another property than their own.
    let segment = tile["segment"]
        .as_str()
        .filter(|s| tile["kind"] == "columns" && Some(*s) != tile["slice"].as_str());
    let asked: InsightParams = serde_json::from_value(json!({
        "measure": tile["measure"],
        "by": tile["slice"].as_str().map(grouping_name),
        "segment": segment.map(grouping_name),
    }))
    .map_err(|e| ApiError::internal(e.to_string()))?;
    figures(ws, &params, &asked)
}

/// A slice as display options name their grouping: "status" is "Status".
fn grouping_name(slice: &str) -> String {
    let mut letters = slice.chars();
    let first = letters.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}
