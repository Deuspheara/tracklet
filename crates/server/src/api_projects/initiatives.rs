//! Public JSON API for initiatives (goals above projects): list them with their rolled-up
//! progress, create and change one, choose its projects, and post updates on it.
//! Entry point: `routes` (merged by the parent).
use super::{resolve_project, valid_name};
use crate::api::{View, Ws, resolve_ws, run, view};
use crate::api_agent::{HEALTH, update_json};
use crate::api_doc::ErrorBody;
use crate::api_planning::{context, date_value, format_day, person};
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
};
use model::*;
use protocol::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::ToSchema;
use uuid::Uuid;

/// `Initiative.status` values by API name.
const STATUSES: [(&str, i64); 5] = [
    ("planned", INITIATIVE_PLANNED),
    ("active", INITIATIVE_ACTIVE),
    ("completed", INITIATIVE_COMPLETED),
    ("proposed", INITIATIVE_PROPOSED),
    ("canceled", INITIATIVE_CANCELED),
];
/// Priority values 0..=4 by API name.
const PRIORITIES: [&str; 5] = ["none", "urgent", "high", "medium", "low"];
const DEFAULT_COLOR: &str = "#26b5ce";

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/initiatives", get(initiatives).post(create))
        .route("/api/v1/initiatives/projects", post(add_project))
        .route("/api/v1/initiatives/{id}", patch(update))
        .route(
            "/api/v1/initiatives/{id}/projects/{project}",
            delete(remove_project),
        )
        .route(
            "/api/v1/initiatives/{id}/updates",
            get(updates).post(post_update),
        )
}

fn live(r: &Row) -> bool {
    matches!(r.get("archived_at"), Some(Value::Null) | None)
}

fn resolve_initiative(v: &View, name_or_id: &str) -> ApiResult<Uuid> {
    let id = Uuid::parse_str(name_or_id).ok();
    v.of(ModelKind::Initiative)
        .filter(|i| live(i))
        .find(|i| Some(i.id) == id || i.str("name").eq_ignore_ascii_case(name_or_id))
        .map(|i| i.id)
        .ok_or_else(|| ApiError::bad(format!("unknown initiative: {name_or_id}")))
}

fn plan(v: &View, initiative: Uuid) -> Option<&Row> {
    v.get(ModelKind::InitiativePlan, initiative_plan_id(initiative))
}

/// The initiative and every live one under it.
fn family(v: &View, initiative: Uuid) -> Vec<Uuid> {
    let mut all = vec![initiative];
    let mut at = 0;
    while at < all.len() {
        let children: Vec<Uuid> = v
            .of(ModelKind::InitiativePlan)
            .filter(|p| p.id_field("parent_id") == Some(all[at]))
            .filter_map(|p| p.id_field("initiative_id"))
            .filter(|c| v.get(ModelKind::Initiative, *c).is_some_and(live))
            .filter(|c| !all.contains(c))
            .collect();
        all.extend(children);
        at += 1;
    }
    all
}

fn initiative_json(v: &View, i: &Row) -> J {
    let linked = |of: &[Uuid]| -> Vec<&Row> {
        let mut seen = vec![];
        v.of(ModelKind::InitiativeProject)
            .filter(|l| l.id_field("initiative_id").is_some_and(|x| of.contains(&x)))
            .filter_map(|l| v.get(ModelKind::Project, l.id_field("project_id")?))
            .filter(|p| live(p))
            .filter(|p| {
                let new = !seen.contains(&p.id);
                seen.push(p.id);
                new
            })
            .collect()
    };
    let projects = linked(&[i.id]);
    // Progress adds up the projects of the sub-initiatives too.
    let rolled_up = linked(&family(v, i.id));
    // Canceled issues are out of scope, as in the app.
    let kinds: Vec<i64> = v
        .of(ModelKind::Issue)
        .filter(|x| live(x))
        .filter(|x| {
            let of = x.id_field("project_id");
            rolled_up.iter().any(|p| Some(p.id) == of)
        })
        .map(|x| {
            x.id_field("state_id")
                .and_then(|s| v.get(ModelKind::WorkflowState, s))
                .map_or(STATE_TODO, |s| s.int("kind"))
        })
        .filter(|k| *k != STATE_CANCELED)
        .collect();
    let health = v
        .of(ModelKind::InitiativeUpdate)
        .filter(|u| u.id_field("initiative_id") == Some(i.id))
        .max_by_key(|u| (u.int("created_at"), u.id))
        .and_then(|u| HEALTH.get(u.int("health") as usize));
    let status = STATUSES.iter().find(|s| s.1 == i.int("status"));
    json!({
        "id": i.id,
        "name": i.str("name"),
        "summary": i.str("summary"),
        "description": i.str("description"),
        "status": status.map_or("planned", |s| s.0),
        "parent_id": plan(v, i.id).and_then(|p| p.id_field("parent_id")),
        "priority": PRIORITIES
            .get(plan(v, i.id).map_or(0, |p| p.int("priority")) as usize),
        "label_ids": plan(v, i.id).map(|p| p.ids("label_ids").to_vec()).unwrap_or_default(),
        "health": health,
        "owner_id": i.id_field("owner_id"),
        "target_date": i.get("target_date").and_then(Value::as_int).map(format_day),
        "projects": projects.iter().map(|p| json!({"id": p.id, "name": p.str("name")})).collect::<Vec<_>>(),
        "issues": kinds.len(),
        "done": kinds.iter().filter(|k| **k == STATE_DONE).count(),
    })
}

#[utoipa::path(
    get, path = "/api/v1/initiatives", operation_id = "listInitiatives", tag = "initiatives",
    params(Ws),
    responses((status = 200, description = "`initiatives`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn initiatives(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let out: Vec<J> = v
        .of(ModelKind::Initiative)
        .filter(|i| live(i))
        .map(|i| initiative_json(&v, i))
        .collect();
    Ok(Json(json!({ "initiatives": out })))
}

fn membership(initiative: Uuid, project: Uuid) -> Op {
    let id = initiative_project_id(initiative, project);
    Op::Insert {
        model: ModelKind::InitiativeProject,
        id,
        fields: InitiativeProject {
            id,
            initiative_id: initiative,
            project_id: project,
        }
        .to_fields(),
    }
}

#[derive(Deserialize, ToSchema)]
struct NewInitiative {
    workspace: Option<Uuid>,
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
    /// `planned`, `active`, `completed`, `proposed` or `canceled` (`STATUSES`); planned when
    /// omitted.
    status: Option<String>,
    owner_id: Option<Uuid>,
    /// Project names or ids.
    #[serde(default)]
    projects: Vec<String>,
    /// Name or id of the initiative this one sits under.
    parent: Option<String>,
    /// `none`, `urgent`, `high`, `medium` or `low` (`PRIORITIES`); none when omitted.
    priority: Option<String>,
}

#[utoipa::path(
    post, path = "/api/v1/initiatives", operation_id = "createInitiative", tag = "initiatives",
    request_body = NewInitiative,
    responses((status = 200, description = "The new initiative.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, an unknown project or initiative, or a value not understood.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewInitiative>,
) -> ApiResult<Json<J>> {
    let ws = Ws {
        workspace: b.workspace,
    };
    let ctx = st.ctx_for(&a, resolve_ws(&a, &ws)?).await?;
    let v = view(&st, &ctx).await?;
    let wanted = b.status.as_deref().unwrap_or("planned");
    let status = STATUSES
        .iter()
        .find(|s| s.0 == wanted)
        .map(|s| s.1)
        .ok_or_else(|| ApiError::bad("unknown initiative status"))?;
    let id = Uuid::now_v7();
    let initiative = Initiative {
        id,
        name: valid_name(&b.name)?,
        summary: b.summary,
        description: b.description,
        status,
        owner_id: b.owner_id,
        target_date: None,
        color: DEFAULT_COLOR.to_string(),
        created_at: st.engine.clock.now_ms(),
        archived_at: None,
    };
    let mut ops = vec![Op::Insert {
        model: ModelKind::Initiative,
        id,
        fields: initiative.to_fields(),
    }];
    let parent_id = b
        .parent
        .as_deref()
        .map(|p| resolve_initiative(&v, p))
        .transpose()?;
    let wanted = b.priority.as_deref().unwrap_or("none");
    let priority = PRIORITIES
        .iter()
        .position(|p| *p == wanted)
        .ok_or_else(|| ApiError::bad("unknown priority"))? as i64;
    if parent_id.is_some() || priority != 0 {
        let row = InitiativePlan {
            id: initiative_plan_id(id),
            initiative_id: id,
            parent_id,
            priority,
            label_ids: vec![],
        };
        ops.push(Op::Insert {
            model: ModelKind::InitiativePlan,
            id: row.id,
            fields: row.to_fields(),
        });
    }
    for p in &b.projects {
        let op = membership(id, resolve_project(&v, p)?);
        if !ops.iter().any(|o| o.target() == op.target()) {
            ops.push(op);
        }
    }
    run(&st, &ctx, ops).await?;
    let v = view(&st, &ctx).await?;
    let i = v
        .get(ModelKind::Initiative, id)
        .ok_or_else(|| ApiError::internal("created initiative not visible"))?;
    Ok(Json(initiative_json(&v, i)))
}

#[derive(Deserialize, ToSchema)]
struct Membership {
    workspace: Option<Uuid>,
    /// Initiative name or id.
    initiative: String,
    /// Project name or id.
    project: String,
}

#[utoipa::path(
    post, path = "/api/v1/initiatives/projects", operation_id = "addInitiativeProject", tag = "initiatives",
    request_body = Membership,
    responses((status = 200, description = "The initiative.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, or an unknown initiative or project.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn add_project(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<Membership>,
) -> ApiResult<Json<J>> {
    let ws = Ws {
        workspace: b.workspace,
    };
    let ctx = st.ctx_for(&a, resolve_ws(&a, &ws)?).await?;
    let v = view(&st, &ctx).await?;
    let initiative = resolve_initiative(&v, &b.initiative)?;
    let project = resolve_project(&v, &b.project)?;
    run(&st, &ctx, vec![membership(initiative, project)]).await?;
    let v = view(&st, &ctx).await?;
    let i = v
        .get(ModelKind::Initiative, initiative)
        .ok_or_else(|| ApiError::internal("initiative not visible"))?;
    Ok(Json(initiative_json(&v, i)))
}

/// The refreshed initiative after a change.
async fn reply(st: &AppState, ctx: &sync_server::AuthCtx, id: Uuid) -> ApiResult<Json<J>> {
    let v = view(st, ctx).await?;
    let i = v
        .get(ModelKind::Initiative, id)
        .ok_or_else(|| ApiError::internal("initiative not visible"))?;
    Ok(Json(initiative_json(&v, i)))
}

#[derive(Deserialize, ToSchema)]
struct InitiativePatch {
    workspace: Option<Uuid>,
    name: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    /// `planned`, `active`, `completed`, `proposed` or `canceled` (`STATUSES`).
    status: Option<String>,
    /// "me", a user's name or id, or "none".
    owner: Option<String>,
    /// `YYYY-MM-DD` or "none".
    target_date: Option<String>,
    /// Name or id of the initiative to sit under, or "none".
    parent: Option<String>,
    /// `none`, `urgent`, `high`, `medium` or `low` (`PRIORITIES`).
    priority: Option<String>,
}

/// The write that sets what an initiative sits under and its priority.
fn plan_op(v: &View, initiative: Uuid, fields: Fields) -> Op {
    let id = initiative_plan_id(initiative);
    if plan(v, initiative).is_some() {
        return Op::Update {
            model: ModelKind::InitiativePlan,
            id,
            fields,
        };
    }
    let mut row = InitiativePlan {
        id,
        initiative_id: initiative,
        parent_id: None,
        priority: 0,
        label_ids: vec![],
    }
    .to_fields();
    row.extend(fields);
    Op::Insert {
        model: ModelKind::InitiativePlan,
        id,
        fields: row,
    }
}

#[utoipa::path(
    patch, path = "/api/v1/initiatives/{id}", operation_id = "updateInitiative", tag = "initiatives",
    params(("id" = String, Path, description = "Initiative name or id.")),
    request_body = InitiativePatch,
    responses((status = 200, description = "The changed initiative.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, an unknown initiative, a value not understood or nothing to change.", body = ErrorBody),
        (status = 404, description = "No such owner.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<InitiativePatch>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let id = resolve_initiative(&v, &id)?;
    let mut f = Fields::new();
    if let Some(n) = &b.name {
        f.insert("name".into(), Value::Str(valid_name(n)?));
    }
    for (field, text) in [("summary", b.summary), ("description", b.description)] {
        if let Some(text) = text {
            f.insert(field.into(), Value::Str(text));
        }
    }
    if let Some(s) = &b.status {
        let status = STATUSES
            .iter()
            .find(|x| x.0 == s)
            .ok_or_else(|| ApiError::bad("unknown initiative status"))?;
        f.insert("status".into(), Value::Int(status.1));
    }
    if let Some(owner) = &b.owner {
        let value = if owner.eq_ignore_ascii_case("none") {
            Value::Null
        } else {
            Value::Id(person(&v, ctx.user_id, owner)?)
        };
        f.insert("owner_id".into(), value);
    }
    if let Some(text) = &b.target_date {
        f.insert("target_date".into(), date_value(text)?);
    }
    let mut planned = Fields::new();
    if let Some(p) = &b.parent {
        let parent = if p.eq_ignore_ascii_case("none") {
            Value::Null
        } else {
            Value::Id(resolve_initiative(&v, p)?)
        };
        planned.insert("parent_id".into(), parent);
    }
    if let Some(p) = &b.priority {
        let priority = crate::api_planning::word(&PRIORITIES, p, "priority")?;
        planned.insert("priority".into(), Value::Int(priority));
    }
    let mut ops = vec![];
    if !f.is_empty() {
        ops.push(Op::Update {
            model: ModelKind::Initiative,
            id,
            fields: f,
        });
    }
    if !planned.is_empty() {
        ops.push(plan_op(&v, id, planned));
    }
    if ops.is_empty() {
        return Err(ApiError::bad("nothing to change"));
    }
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, id).await
}

#[utoipa::path(
    delete, path = "/api/v1/initiatives/{id}/projects/{project}", operation_id = "removeInitiativeProject", tag = "initiatives",
    params(("id" = String, Path, description = "Initiative name or id."), ("project" = String, Path, description = "Project name or id."), Ws),
    responses((status = 200, description = "The initiative.", body = Object),
        (status = 400, description = "A missing workspace, or an unknown initiative or project.", body = ErrorBody),
        (status = 404, description = "The project is not in the initiative.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn remove_project(
    State(st): State<AppState>,
    a: Authed,
    Path((id, project)): Path<(String, String)>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let initiative = resolve_initiative(&v, &id)?;
    let link = initiative_project_id(initiative, resolve_project(&v, &project)?);
    if v.get(ModelKind::InitiativeProject, link).is_none() {
        return Err(ApiError::not_found("that project is not in the initiative"));
    }
    let op = Op::Delete {
        model: ModelKind::InitiativeProject,
        id: link,
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, initiative).await
}

#[utoipa::path(
    get, path = "/api/v1/initiatives/{id}/updates", operation_id = "listInitiativeUpdates", tag = "initiatives",
    params(("id" = String, Path, description = "Initiative name or id."), Ws),
    responses((status = 200, description = "The initiative's `updates`, newest first.", body = Object),
        (status = 400, description = "A missing workspace or an unknown initiative.", body = ErrorBody))
)]
async fn updates(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let initiative = resolve_initiative(&v, &id)?;
    let mut found: Vec<&Row> = v
        .of(ModelKind::InitiativeUpdate)
        .filter(|u| u.id_field("initiative_id") == Some(initiative))
        .collect();
    found.sort_by_key(|u| std::cmp::Reverse((u.int("created_at"), u.id)));
    let out: Vec<J> = found.iter().map(|u| update_json(&v, u)).collect();
    Ok(Json(json!({ "updates": out })))
}

#[derive(Deserialize, ToSchema)]
#[schema(as = NewInitiativeUpdate)]
struct NewUpdate {
    workspace: Option<Uuid>,
    /// `on_track`, `at_risk` or `off_track`.
    health: String,
    body: String,
}

#[utoipa::path(
    post, path = "/api/v1/initiatives/{id}/updates", operation_id = "postInitiativeUpdate", tag = "initiatives",
    params(("id" = String, Path, description = "Initiative name or id.")),
    request_body = NewUpdate,
    responses((status = 200, description = "The new update's `id`.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, an unknown initiative or a value not understood.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn post_update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<NewUpdate>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let initiative = resolve_initiative(&v, &id)?;
    let health = crate::api_planning::word(&HEALTH, &b.health, "health")?;
    if b.body.trim().is_empty() {
        return Err(ApiError::bad("an update needs a text"));
    }
    let update = Uuid::now_v7();
    let row = InitiativeUpdate {
        id: update,
        initiative_id: initiative,
        author_id: ctx.user_id,
        health,
        body: b.body,
        created_at: st.engine.clock.now_ms(),
    };
    let op = Op::Insert {
        model: ModelKind::InitiativeUpdate,
        id: update,
        fields: row.to_fields(),
    };
    run(&st, &ctx, vec![op]).await?;
    Ok(Json(json!({ "id": update })))
}
