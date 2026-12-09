//! The public API's issue and project actions beyond filing and editing: relations, archive and
//! delete, project changes and updates, and reading attached files.
//!
//! Owns: `routes`, `relations_json`, `attachments_json`. Entry point: `routes`
//! (merged by `lib.rs`). Depends on: `api` (view, writes), the same pipeline and permissions.
use crate::api::{View, Ws, issue_json, resolve_issue, resolve_ws, run, view};
use crate::api_doc::ErrorBody;
use crate::api_planning::{context, date_value, live, person};
use crate::api_projects::{resolve_project, status_value, valid_name};
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
};
use base64::Engine as _;
use model::*;
use object_store::{ObjectStoreExt, path::Path as OPath};
use protocol::Op;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sync_server::AuthCtx;
use utoipa::ToSchema;
use uuid::Uuid;

/// Largest file returned in a reply.
const READ_LIMIT: i64 = 5 * 1024 * 1024;
/// Largest text returned in a reply, in characters.
const TEXT_LIMIT: usize = 200_000;
pub(crate) const HEALTH: [&str; 3] = ["on_track", "at_risk", "off_track"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/issues/{id}/relations", post(add_relation))
        .route(
            "/api/v1/issues/{id}/relations/{other}",
            delete(remove_relation),
        )
        .route("/api/v1/issues/{id}/archive", post(archive))
        .route("/api/v1/issues/{id}/trash", post(trash))
        .route("/api/v1/projects/{id}", patch(update_project))
        .route(
            "/api/v1/projects/{id}/updates",
            get(project_updates).post(post_update),
        )
        .route("/api/v1/attachments/{id}", get(read_attachment))
}

fn issue(v: &View, id: &str) -> ApiResult<Row> {
    resolve_issue(v, id).ok_or_else(|| ApiError::not_found(format!("issue not found: {id}")))
}

/// The refreshed issue after a change.
async fn reply(st: &AppState, ctx: &AuthCtx, id: Uuid) -> ApiResult<Json<J>> {
    let v = view(st, ctx).await?;
    let r = v
        .get(ModelKind::Issue, id)
        .ok_or_else(|| ApiError::not_found("issue not found"))?;
    let mut j = issue_json(&v, r);
    j["relations"] = relations_json(&v, id);
    j["deleted"] = json!(v.get(ModelKind::IssueTrash, issue_trash_id(id)).is_some());
    Ok(Json(j))
}

// ---------- relations ----------

/// The relations of `issue` as read from its side.
pub(crate) fn relations_json(v: &View, issue: Uuid) -> J {
    let list: Vec<J> = v
        .of(ModelKind::IssueRelation)
        .filter_map(|r| {
            let (a, b) = (r.id_field("issue_id")?, r.id_field("related_issue_id")?);
            let (kind, other) = match (a == issue, b == issue, r.int("kind")) {
                (true, _, RELATION_BLOCKS) => ("blocks", b),
                (_, true, RELATION_BLOCKS) => ("blocked_by", a),
                (true, _, RELATION_RELATED) => ("related", b),
                (_, true, RELATION_RELATED) => ("related", a),
                (true, _, RELATION_DUPLICATE) => ("duplicate_of", b),
                (_, true, RELATION_DUPLICATE) => ("duplicated_by", a),
                _ => return None,
            };
            let other = v.get(ModelKind::Issue, other)?;
            if v.get(ModelKind::IssueTrash, issue_trash_id(other.id))
                .is_some()
            {
                return None;
            }
            let shown = issue_json(v, other);
            Some(json!({
                "kind": kind,
                "issue": shown["identifier"],
                "title": shown["title"],
            }))
        })
        .collect();
    json!(list)
}

/// The status an issue takes when it is marked as a duplicate: the team's canceled status named
/// "Duplicate", else the one it has if that is canceled, else the first canceled one.
fn duplicate_state(v: &View, issue: &Row) -> Option<Uuid> {
    let team = issue.id_field("team_id");
    let now = issue.id_field("state_id");
    let mut canceled: Vec<&Row> = v
        .of(ModelKind::WorkflowState)
        .filter(|s| s.id_field("team_id") == team && s.int("kind") == STATE_CANCELED)
        .collect();
    canceled.sort_by_key(|s| (s.str("position").to_string(), s.id));
    let to = canceled
        .iter()
        .find(|s| s.str("name").eq_ignore_ascii_case("duplicate"))
        .or_else(|| canceled.iter().find(|s| Some(s.id) == now))
        .or_else(|| canceled.first())?
        .id;
    (Some(to) != now).then_some(to)
}

#[derive(Deserialize, ToSchema)]
struct NewRelation {
    workspace: Option<Uuid>,
    /// `blocks`, `blocked_by`, `related` or `duplicate_of`.
    kind: String,
    /// The other issue.
    other: String,
}

#[utoipa::path(
    post, path = "/api/v1/issues/{id}/relations", operation_id = "addRelation", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = NewRelation,
    responses((status = 200, description = "The issue with its relations.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn add_relation(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<NewRelation>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let (this, other) = (issue(&v, &id)?, issue(&v, &b.other)?);
    if this.id == other.id {
        return Err(ApiError::bad("an issue cannot be related to itself"));
    }
    let related = v.of(ModelKind::IssueRelation).any(|r| {
        let ends = (r.id_field("issue_id"), r.id_field("related_issue_id"));
        ends == (Some(this.id), Some(other.id)) || ends == (Some(other.id), Some(this.id))
    });
    if related {
        return Err(ApiError::bad("those issues are already related"));
    }
    let (from, to, kind) = match b.kind.as_str() {
        "blocks" => (&this, &other, RELATION_BLOCKS),
        "blocked_by" => (&other, &this, RELATION_BLOCKS),
        "related" => (&this, &other, RELATION_RELATED),
        "duplicate_of" | "duplicate" => (&this, &other, RELATION_DUPLICATE),
        _ => {
            return Err(ApiError::bad(
                "kind must be blocks, blocked_by, related or duplicate_of",
            ));
        }
    };
    let rel = Uuid::now_v7();
    let row = IssueRelation {
        id: rel,
        team_id: from.id_field("team_id").unwrap_or_default(),
        issue_id: from.id,
        related_issue_id: to.id,
        kind,
    };
    let mut ops = vec![Op::Insert {
        model: ModelKind::IssueRelation,
        id: rel,
        fields: row.to_fields(),
    }];
    // As in the app, marking a duplicate also closes it.
    if kind == RELATION_DUPLICATE
        && let Some(state) = duplicate_state(&v, &this)
    {
        ops.push(Op::Update {
            model: ModelKind::Issue,
            id: this.id,
            fields: Fields::from([("state_id".to_string(), Value::Id(state))]),
        });
    }
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, this.id).await
}

#[utoipa::path(
    delete, path = "/api/v1/issues/{id}/relations/{other}", operation_id = "removeRelation", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), ("other" = String, Path, description = "The other issue's id or identifier."), Ws),
    responses((status = 200, description = "The issue with its relations.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue, or the two are not related.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn remove_relation(
    State(st): State<AppState>,
    a: Authed,
    Path((id, other)): Path<(String, String)>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let (this, other) = (issue(&v, &id)?, issue(&v, &other)?);
    let ops: Vec<Op> = v
        .of(ModelKind::IssueRelation)
        .filter(|r| {
            let ends = (r.id_field("issue_id"), r.id_field("related_issue_id"));
            ends == (Some(this.id), Some(other.id)) || ends == (Some(other.id), Some(this.id))
        })
        .map(|r| Op::Delete {
            model: ModelKind::IssueRelation,
            id: r.id,
        })
        .collect();
    if ops.is_empty() {
        return Err(ApiError::not_found("those issues are not related"));
    }
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, this.id).await
}

// ---------- archive and delete ----------

#[derive(Deserialize, Default, ToSchema)]
#[schema(as = IssueArchiving)]
struct Putting {
    workspace: Option<Uuid>,
    /// Bring it back instead.
    #[serde(default)]
    restore: bool,
}

/// `restore` also takes back a deletion.
fn restore_ops(v: &View, issue: Uuid) -> Vec<Op> {
    let mark = issue_trash_id(issue);
    let mut ops: Vec<Op> = v
        .get(ModelKind::IssueTrash, mark)
        .map(|_| Op::Delete {
            model: ModelKind::IssueTrash,
            id: mark,
        })
        .into_iter()
        .collect();
    ops.push(Op::Unarchive {
        model: ModelKind::Issue,
        id: issue,
    });
    ops
}

#[utoipa::path(
    post, path = "/api/v1/issues/{id}/archive", operation_id = "archiveIssue", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = Putting,
    responses((status = 200, description = "The issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn archive(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<Putting>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let this = issue(&v, &id)?;
    let ops = if b.restore {
        restore_ops(&v, this.id)
    } else {
        vec![Op::Archive {
            model: ModelKind::Issue,
            id: this.id,
        }]
    };
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, this.id).await
}

/// Delete an issue as the app does: restorable for `TRASH_DAYS` days.
#[utoipa::path(
    post, path = "/api/v1/issues/{id}/trash", operation_id = "trashIssue", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = Putting,
    responses((status = 200, description = "The issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn trash(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<Putting>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let this = issue(&v, &id)?;
    let ops = if b.restore {
        restore_ops(&v, this.id)
    } else {
        let mark = IssueTrash {
            id: issue_trash_id(this.id),
            team_id: this.id_field("team_id").unwrap_or_default(),
            issue_id: this.id,
            deleted_at: st.engine.clock.now_ms(),
        };
        let mut ops = vec![];
        if live(&this) {
            ops.push(Op::Archive {
                model: ModelKind::Issue,
                id: this.id,
            });
        }
        ops.push(Op::Insert {
            model: ModelKind::IssueTrash,
            id: mark.id,
            fields: mark.to_fields(),
        });
        ops
    };
    run(&st, &ctx, ops).await?;
    reply(&st, &ctx, this.id).await
}

// ---------- projects ----------

#[derive(Deserialize, ToSchema)]
struct ProjectPatch {
    workspace: Option<Uuid>,
    name: Option<String>,
    summary: Option<String>,
    status: Option<String>,
    /// `YYYY-MM-DD` or "none".
    start_date: Option<String>,
    target_date: Option<String>,
    /// "me", a user's name or id, or "none".
    lead_id: Option<String>,
    /// A Phosphor icon name (see `POST /api/v1/projects`).
    icon: Option<String>,
}

#[utoipa::path(
    patch, path = "/api/v1/projects/{id}", operation_id = "updateProject", tag = "projects",
    params(("id" = String, Path, description = "Project name or id.")),
    request_body = ProjectPatch,
    responses((status = 200, description = "The changed project.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, an unknown project or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such lead.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update_project(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<ProjectPatch>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let project = resolve_project(&v, &id)?;
    let mut f = Fields::new();
    if let Some(n) = &b.name {
        f.insert("name".into(), Value::Str(valid_name(n)?));
    }
    if let Some(s) = b.summary {
        f.insert("summary".into(), Value::Str(s.chars().take(2000).collect()));
    }
    if let Some(s) = &b.status {
        let state = status_value(s).ok_or_else(|| ApiError::bad("unknown project status"))?;
        f.insert("state".into(), Value::Int(state));
    }
    for (field, wanted) in [
        ("start_date", &b.start_date),
        ("target_date", &b.target_date),
    ] {
        let Some(text) = wanted else { continue };
        f.insert(field.into(), date_value(text)?);
    }
    if let Some(lead) = &b.lead_id {
        let value = if lead.eq_ignore_ascii_case("none") {
            Value::Null
        } else {
            Value::Id(person(&v, ctx.user_id, lead)?)
        };
        f.insert("lead_id".into(), value);
    }
    let icon = match &b.icon {
        Some(i) => Some(crate::api_projects::icon_op(&v, project, i)?),
        None => None,
    };
    if f.is_empty() && icon.is_none() {
        return Err(ApiError::bad("nothing to change"));
    }
    let mut ops = Vec::new();
    if !f.is_empty() {
        ops.push(Op::Update {
            model: ModelKind::Project,
            id: project,
            fields: f,
        });
    }
    ops.extend(icon);
    run(&st, &ctx, ops).await?;
    let v = view(&st, &ctx).await?;
    let p = v
        .get(ModelKind::Project, project)
        .ok_or_else(|| ApiError::not_found("project not found"))?;
    Ok(Json(crate::api_projects::project_json(&v, p)))
}

pub(crate) fn update_json(v: &View, u: &Row) -> J {
    let author = u
        .id_field("author_id")
        .and_then(|a| v.get(ModelKind::User, a));
    json!({
        "id": u.id,
        "author": author.map(|a| a.str("name")),
        "health": HEALTH.get(u.int("health").clamp(0, 2) as usize),
        "body": u.str("body"),
        "created_at": u.int("created_at"),
    })
}

#[utoipa::path(
    get, path = "/api/v1/projects/{id}/updates", operation_id = "listProjectUpdates", tag = "projects",
    params(("id" = String, Path, description = "Project name or id."), Ws),
    responses((status = 200, description = "The project's `updates`, newest first.", body = Object),
        (status = 400, description = "A missing workspace or an unknown project.", body = ErrorBody))
)]
async fn project_updates(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let project = resolve_project(&v, &id)?;
    let mut found: Vec<&Row> = v
        .of(ModelKind::ProjectUpdate)
        .filter(|u| u.id_field("project_id") == Some(project))
        .collect();
    found.sort_by_key(|u| std::cmp::Reverse(u.int("created_at")));
    let out: Vec<J> = found.iter().map(|u| update_json(&v, u)).collect();
    Ok(Json(json!({ "updates": out })))
}

#[derive(Deserialize, ToSchema)]
#[schema(as = NewProjectUpdate)]
struct NewUpdate {
    workspace: Option<Uuid>,
    /// `on_track`, `at_risk` or `off_track`.
    health: String,
    body: String,
}

#[utoipa::path(
    post, path = "/api/v1/projects/{id}/updates", operation_id = "postProjectUpdate", tag = "projects",
    params(("id" = String, Path, description = "Project name or id.")),
    request_body = NewUpdate,
    responses((status = 200, description = "The new update's `id`.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, an unknown project or a value not understood.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn post_update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<NewUpdate>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let project = resolve_project(&v, &id)?;
    let health = HEALTH
        .iter()
        .position(|h| *h == b.health)
        .ok_or_else(|| ApiError::bad("health must be on_track, at_risk or off_track"))?;
    if b.body.trim().is_empty() || b.body.len() > 10_000 {
        return Err(ApiError::bad("an update is 1..10000 bytes"));
    }
    let update = Uuid::now_v7();
    let row = ProjectUpdate {
        id: update,
        project_id: project,
        author_id: ctx.user_id,
        health: health as i64,
        body: b.body,
        created_at: st.engine.clock.now_ms(),
    };
    run(
        &st,
        &ctx,
        vec![Op::Insert {
            model: ModelKind::ProjectUpdate,
            id: update,
            fields: row.to_fields(),
        }],
    )
    .await?;
    Ok(Json(json!({ "id": update })))
}

// ---------- attachments ----------

/// The files of `issue`, without their content.
pub(crate) fn attachments_json(v: &View, issue: Uuid) -> J {
    let mut files: Vec<&Row> = v
        .of(ModelKind::Attachment)
        .filter(|f| f.id_field("issue_id") == Some(issue))
        .collect();
    files.sort_by_key(|f| (f.int("created_at"), f.id));
    let list: Vec<J> = files
        .iter()
        .map(|f| {
            json!({
                "id": f.id,
                "filename": f.str("filename"),
                "content_type": f.str("content_type"),
                "size": f.int("size"),
            })
        })
        .collect();
    json!(list)
}

/// One file with its content: `text` for textual types, `base64` for the others.
#[utoipa::path(
    get, path = "/api/v1/attachments/{id}", operation_id = "readAttachment", tag = "issues",
    params(("id" = Uuid, Path, description = "Attachment id."), Ws),
    responses((status = 200, description = "The file's `filename`, `content_type` and `size`, with `text` and `truncated` for a textual type, else `base64`.", body = Object),
        (status = 400, description = "A missing workspace, or a file larger than 5 MB.", body = ErrorBody),
        (status = 404, description = "No such attachment, or no stored file.", body = ErrorBody))
)]
async fn read_attachment(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<Uuid>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ws = resolve_ws(&a, &q)?;
    let (row, key) = crate::attachments::readable_attachment(&st, &a, ws, id).await?;
    let (size, kind) = (row.int("size"), row.str("content_type").to_string());
    if size > READ_LIMIT {
        return Err(ApiError::bad("the file is larger than 5 MB"));
    }
    let blobs = st
        .blobs
        .clone()
        .ok_or_else(|| ApiError::not_found("attachments are not configured"))?;
    let object = match blobs.s3.get(&OPath::from(key.as_str())).await {
        Err(object_store::Error::NotFound { .. }) => {
            return Err(ApiError::not_found("attachment has no stored file"));
        }
        r => r.map_err(ApiError::internal)?,
    };
    // The row's size is what its writer declared: the stored object is what counts.
    if object.meta.size > READ_LIMIT as u64 {
        return Err(ApiError::bad("the file is larger than 5 MB"));
    }
    let bytes = object.bytes().await.map_err(ApiError::internal)?;
    let mut out = json!({
        "filename": row.str("filename"),
        "content_type": kind,
        "size": bytes.len(),
    });
    if kind.starts_with("text/") || kind == "application/json" {
        let text = String::from_utf8_lossy(&bytes);
        let cut: String = text.chars().take(TEXT_LIMIT).collect();
        out["truncated"] = json!(cut.len() < text.len());
        out["text"] = json!(cut);
    } else {
        out["base64"] = json!(base64::engine::general_purpose::STANDARD.encode(&bytes));
    }
    Ok(Json(out))
}
