//! Milestones in the public API: add one to a project, change it, complete it or delete it.
//! Entry point: `routes` (merged by the parent); `milestone_json` for project replies.
use super::{resolve_project, valid_name};
use crate::api::{View, run, view};
use crate::api_doc::ErrorBody;
use crate::api_planning::{context, date_value, find, format_day};
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{patch, post},
};
use model::*;
use protocol::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/milestones", post(create))
        .route("/api/v1/milestones/{id}", patch(update).delete(remove))
}

pub(super) fn milestone_json(m: &Row) -> J {
    let day = |field: &str| m.get(field).and_then(Value::as_int).map(format_day);
    json!({
        "id": m.id,
        "name": m.str("name"),
        "description": m.str("description"),
        "target_date": day("target_date"),
        "completed": m.get("completed_at").and_then(Value::as_int).is_some(),
    })
}

/// The milestone `wanted` names, looked for in `project` when one is given.
fn milestone<'a>(v: &'a View, project: Option<&str>, wanted: &str) -> ApiResult<&'a Row> {
    let project = project.map(|p| resolve_project(v, p)).transpose()?;
    find(v, ModelKind::Milestone, "name", wanted, |m| {
        project.is_none() || m.id_field("project_id") == project
    })
}

#[derive(Deserialize, ToSchema)]
struct NewMilestone {
    workspace: Option<Uuid>,
    /// Project name or id.
    project: String,
    name: String,
    description: Option<String>,
    /// `YYYY-MM-DD`.
    target_date: Option<String>,
}

#[utoipa::path(
    post, path = "/api/v1/milestones", operation_id = "createMilestone", tag = "projects",
    request_body = NewMilestone,
    responses((status = 200, description = "The new milestone.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, an unknown project or a value not understood.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewMilestone>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let project_id = resolve_project(&v, &b.project)?;
    let last = v
        .of(ModelKind::Milestone)
        .filter(|m| m.id_field("project_id") == Some(project_id))
        .map(|m| m.str("sort_key").to_string())
        .max();
    let target_date = match &b.target_date {
        Some(text) => date_value(text)?.as_int(),
        None => None,
    };
    let id = Uuid::now_v7();
    let milestone = Milestone {
        id,
        project_id,
        name: valid_name(&b.name)?,
        description: b.description,
        target_date,
        sort_key: fracindex::between(last.as_deref(), None),
        completed_at: None,
    };
    let op = Op::Insert {
        model: ModelKind::Milestone,
        id,
        fields: milestone.to_fields(),
    };
    run(&st, &ctx, vec![op]).await?;
    let v = view(&st, &ctx).await?;
    let m = v
        .get(ModelKind::Milestone, id)
        .ok_or_else(|| ApiError::internal("created milestone not visible"))?;
    Ok(Json(milestone_json(m)))
}

#[derive(Deserialize, ToSchema)]
struct MilestonePatch {
    workspace: Option<Uuid>,
    /// Where to look for a milestone named rather than identified.
    project: Option<String>,
    name: Option<String>,
    description: Option<String>,
    /// `YYYY-MM-DD` or "none".
    target_date: Option<String>,
    completed: Option<bool>,
}

#[utoipa::path(
    patch, path = "/api/v1/milestones/{id}", operation_id = "updateMilestone", tag = "projects",
    params(("id" = String, Path, description = "Milestone name or id.")),
    request_body = MilestonePatch,
    responses((status = 200, description = "The changed milestone.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such milestone.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<MilestonePatch>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let m = milestone(&v, b.project.as_deref(), &id)?;
    let mut fields = Fields::new();
    if let Some(n) = &b.name {
        fields.insert("name".into(), Value::Str(valid_name(n)?));
    }
    if let Some(d) = &b.description {
        fields.insert("description".into(), Value::Str(d.clone()));
    }
    if let Some(text) = &b.target_date {
        fields.insert("target_date".into(), date_value(text)?);
    }
    // Completing one that is already complete keeps when it was.
    if let Some(done) = b.completed
        && done != m.get("completed_at").and_then(Value::as_int).is_some()
    {
        let at = if done {
            Value::Int(st.engine.clock.now_ms())
        } else {
            Value::Null
        };
        fields.insert("completed_at".into(), at);
    }
    let id = m.id;
    if !fields.is_empty() {
        let op = Op::Update {
            model: ModelKind::Milestone,
            id,
            fields,
        };
        run(&st, &ctx, vec![op]).await?;
    }
    let v = view(&st, &ctx).await?;
    let m = v
        .get(ModelKind::Milestone, id)
        .ok_or_else(|| ApiError::not_found("milestone not found"))?;
    Ok(Json(milestone_json(m)))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Where {
    workspace: Option<Uuid>,
    project: Option<String>,
}

/// Delete a milestone; its issues stay in the project.
#[utoipa::path(
    delete, path = "/api/v1/milestones/{id}", operation_id = "deleteMilestone", tag = "projects",
    params(("id" = String, Path, description = "Milestone name or id."), Where),
    responses((status = 200, description = "The `deleted` milestone's id.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such milestone.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Where>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let id = milestone(&v, q.project.as_deref(), &id)?.id;
    let op = Op::Delete {
        model: ModelKind::Milestone,
        id,
    };
    run(&st, &ctx, vec![op]).await?;
    Ok(Json(json!({ "deleted": id })))
}
