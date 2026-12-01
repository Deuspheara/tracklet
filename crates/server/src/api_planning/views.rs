//! Saved views in the public API: a named filter with its layout, shared or personal.
//!
//! Owns: `routes`. Entry point: `routes` (merged by the parent). Depends on: `view_filter`.
use super::view_filter::{Condition, Show, clause, display_json, display_shown, shown};
use super::{context, find};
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
use sync_server::AuthCtx;
use utoipa::ToSchema;
use uuid::Uuid;

/// Longest a stored filter may be, in bytes.
const FILTER_MAX: usize = 20_000;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/views", get(views).post(create))
        .route("/api/v1/views/{id}", patch(update).delete(remove))
}

fn view_json(v: &View, row: &Row) -> J {
    let stored: J = serde_json::from_str(row.str("filter")).unwrap_or_default();
    let conditions: Vec<J> = stored["clauses"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| shown(v, c))
        .collect();
    let team = row
        .id_field("team_id")
        .and_then(|t| v.get(ModelKind::Team, t));
    let owner = row
        .id_field("owner_id")
        .and_then(|o| v.get(ModelKind::User, o));
    let mut out = json!({
        "id": row.id,
        "name": row.str("name"),
        "team": team.map(|t| t.str("key")),
        "shared": row.get("shared") == Some(&Value::Bool(true)),
        "owner": owner.map(|o| o.str("name")),
        "match": if stored["any"] == json!(true) { "any" } else { "all" },
        "conditions": conditions,
        // Nested groups are made in the apps; they are kept, and counted here.
        "groups": stored["groups"].as_array().map_or(0, Vec::len),
    });
    if let (Some(out), J::Object(display)) =
        (out.as_object_mut(), display_shown(&stored["display"]))
    {
        out.extend(display);
    }
    out
}

async fn reply(st: &AppState, ctx: &AuthCtx, id: Uuid) -> ApiResult<Json<J>> {
    let v = view(st, ctx).await?;
    let row = v
        .get(ModelKind::View, id)
        .ok_or_else(|| ApiError::internal("view not visible"))?;
    Ok(Json(view_json(&v, row)))
}

#[utoipa::path(
    get, path = "/api/v1/views", operation_id = "listViews", tag = "views",
    params(Ws),
    responses((status = 200, description = "`views`, by name.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn views(State(st): State<AppState>, a: Authed, Query(q): Query<Ws>) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let mut found: Vec<&Row> = v.of(ModelKind::View).collect();
    found.sort_by_key(|r| (r.str("name").to_lowercase(), r.id));
    let out: Vec<J> = found.iter().map(|r| view_json(&v, r)).collect();
    Ok(Json(json!({ "views": out })))
}

#[derive(Deserialize, Default, ToSchema)]
#[schema(as = ViewFields)]
struct Asked {
    workspace: Option<Uuid>,
    name: Option<String>,
    /// Team key or id, or "none" for a view of the whole workspace.
    team: Option<String>,
    /// Seen by others; a new view is, unless said otherwise.
    shared: Option<bool>,
    conditions: Option<Vec<Condition>>,
    /// "all" (default) or "any" of the conditions.
    #[serde(rename = "match")]
    matching: Option<String>,
    #[serde(flatten)]
    show: Show,
}

/// The team asked for; `keep` when nothing is said.
fn team_of(v: &View, asked: &Option<String>, keep: Option<Uuid>) -> ApiResult<Option<Uuid>> {
    match asked.as_deref() {
        None => Ok(keep),
        Some(t) if t.eq_ignore_ascii_case("none") => Ok(None),
        Some(t) => resolve_team(v, t)
            .map(Some)
            .ok_or_else(|| ApiError::not_found("team not found")),
    }
}

/// The text to store: `stored` with what `b` asks for.
fn filter_text(
    v: &View,
    me: Uuid,
    team: Option<Uuid>,
    now_ms: i64,
    mut stored: J,
    b: &Asked,
) -> ApiResult<String> {
    if let Some(conditions) = &b.conditions {
        let clauses = conditions
            .iter()
            .map(|c| clause(v, me, team, now_ms, c))
            .collect::<ApiResult<Vec<J>>>()?;
        stored["clauses"] = json!(clauses);
        stored["groups"] = json!([]);
        if let Some(old) = stored.as_object_mut() {
            // The one-value-per-property keys of old views would still narrow it.
            old.retain(|k, _| matches!(k.as_str(), "clauses" | "groups" | "any" | "display"));
        }
    }
    if let Some(m) = &b.matching {
        stored["any"] = json!(super::word(&["all", "any"], m, "match")? == 1);
    }
    stored["display"] = display_json(&stored["display"], &b.show)?;
    let text = stored.to_string();
    if text.len() > FILTER_MAX {
        return Err(ApiError::bad("too many conditions"));
    }
    Ok(text)
}

#[utoipa::path(
    post, path = "/api/v1/views", operation_id = "createView", tag = "views",
    request_body = Asked,
    responses((status = 200, description = "The new view.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create(State(st): State<AppState>, a: Authed, Json(b): Json<Asked>) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let name = valid_name(b.name.as_deref().unwrap_or(""))?;
    let team = team_of(&v, &b.team, None)?;
    let empty = json!({ "clauses": [], "any": false, "groups": [] });
    let filter = filter_text(&v, ctx.user_id, team, st.engine.clock.now_ms(), empty, &b)?;
    let id = Uuid::now_v7();
    let row = model::View {
        id,
        owner_id: ctx.user_id,
        team_id: team,
        name,
        filter,
        shared: b.shared.unwrap_or(true),
    };
    let op = Op::Insert {
        model: ModelKind::View,
        id,
        fields: row.to_fields(),
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, id).await
}

#[utoipa::path(
    patch, path = "/api/v1/views/{id}", operation_id = "updateView", tag = "views",
    params(("id" = String, Path, description = "View name or id.")),
    request_body = Asked,
    responses((status = 200, description = "The changed view.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such view or team.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<Asked>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let row = find(&v, ModelKind::View, "name", &id, |_| true)?;
    let team = team_of(&v, &b.team, row.id_field("team_id"))?;
    let stored: J = serde_json::from_str(row.str("filter")).unwrap_or_else(|_| json!({}));
    let filter = filter_text(&v, ctx.user_id, team, st.engine.clock.now_ms(), stored, &b)?;
    let mut fields = Fields::from([("filter".to_string(), Value::Str(filter))]);
    if let Some(name) = &b.name {
        fields.insert("name".into(), Value::Str(valid_name(name)?));
    }
    if b.team.is_some() {
        fields.insert("team_id".into(), team.map_or(Value::Null, Value::Id));
    }
    if let Some(shared) = b.shared {
        fields.insert("shared".into(), Value::Bool(shared));
    }
    let id = row.id;
    let op = Op::Update {
        model: ModelKind::View,
        id,
        fields,
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, id).await
}

#[utoipa::path(
    delete, path = "/api/v1/views/{id}", operation_id = "deleteView", tag = "views",
    params(("id" = String, Path, description = "View name or id."), Ws),
    responses((status = 200, description = "The `deleted` view's id.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such view.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let id = find(&v, ModelKind::View, "name", &id, |_| true)?.id;
    let op = Op::Delete {
        model: ModelKind::View,
        id,
    };
    run(&st, &ctx, vec![op]).await?;
    Ok(Json(json!({ "deleted": id })))
}
