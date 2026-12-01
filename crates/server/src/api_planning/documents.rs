//! Documents in the public API: markdown pages of a workspace, team, project or issue.
//!
//! Owns: `routes`. Entry point: `routes` (merged by the parent).
use super::{context, find, live};
use crate::api::{View, Ws, identifier, resolve_issue, resolve_team, run, view};
use crate::api_doc::ErrorBody;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use model::*;
use protocol::Op;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sync_server::AuthCtx;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/documents", get(documents).post(create))
        .route("/api/v1/documents/{id}", get(read).patch(update))
        .route("/api/v1/documents/{id}/archive", post(archive))
}

/// A document without its text.
fn summary(v: &View, d: &Row) -> J {
    let named = |kind, field: &str, label: &str| {
        d.id_field(field)
            .and_then(|id| v.get(kind, id))
            .map(|r| r.str(label).to_string())
    };
    let issue = d
        .id_field("issue_id")
        .and_then(|i| v.get(ModelKind::Issue, i));
    json!({
        "id": d.id,
        "title": d.str("title"),
        "team": named(ModelKind::Team, "team_id", "key"),
        "project": named(ModelKind::Project, "project_id", "name"),
        "issue": issue.map(|i| identifier(v, i)),
        "author": named(ModelKind::User, "creator_id", "name"),
        "template": d.get("is_template") == Some(&Value::Bool(true)),
        "archived": !live(d),
        "created_at": d.int("created_at"),
    })
}

fn full(v: &View, d: &Row) -> J {
    let mut out = summary(v, d);
    out["content"] = json!(match d.get("content") {
        Some(Value::Bytes(b)) => markdown::markdown_of(b),
        _ => String::new(),
    });
    out
}

/// The document `wanted` names; an archived one only by its id.
fn document<'a>(v: &'a View, wanted: &str) -> ApiResult<&'a Row> {
    let id = Uuid::parse_str(wanted).ok();
    find(v, ModelKind::Document, "title", wanted, |d| {
        live(d) || Some(d.id) == id
    })
}

async fn reply(st: &AppState, ctx: &AuthCtx, id: Uuid) -> ApiResult<Json<J>> {
    let v = view(st, ctx).await?;
    let d = v
        .get(ModelKind::Document, id)
        .ok_or_else(|| ApiError::internal("document not visible"))?;
    Ok(Json(full(&v, d)))
}

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
struct DocumentQuery {
    workspace: Option<Uuid>,
    /// Text to look for in titles and content.
    q: Option<String>,
    team: Option<String>,
    project: Option<String>,
}

#[utoipa::path(
    get, path = "/api/v1/documents", operation_id = "listDocuments", tag = "documents",
    params(DocumentQuery),
    responses((status = 200, description = "`documents` that are not archived, by title, without their text.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team or project.", body = ErrorBody))
)]
async fn documents(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<DocumentQuery>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let team = match &q.team {
        Some(t) => Some(resolve_team(&v, t).ok_or_else(|| ApiError::not_found("team not found"))?),
        None => None,
    };
    let project = match &q.project {
        Some(p) => Some(find(&v, ModelKind::Project, "name", p, live)?.id),
        None => None,
    };
    let needle = q.q.as_deref().map(str::to_lowercase);
    let mut found: Vec<&Row> = v
        .of(ModelKind::Document)
        .filter(|d| live(d))
        .filter(|d| team.is_none_or(|t| d.id_field("team_id") == Some(t)))
        .filter(|d| project.is_none_or(|p| d.id_field("project_id") == Some(p)))
        .filter(|d| {
            needle.as_deref().is_none_or(|n| {
                d.str("title").to_lowercase().contains(n)
                    || matches!(d.get("content"), Some(Value::Bytes(b))
                        if richtext::to_plain(b).to_lowercase().contains(n))
            })
        })
        .collect();
    found.sort_by_key(|d| (d.str("title").to_lowercase(), d.id));
    let out: Vec<J> = found.iter().map(|d| summary(&v, d)).collect();
    Ok(Json(json!({ "documents": out })))
}

#[utoipa::path(
    get, path = "/api/v1/documents/{id}", operation_id = "getDocument", tag = "documents",
    params(("id" = String, Path, description = "Document title or id; an archived one by id only."), Ws),
    responses((status = 200, description = "The document with its markdown `content`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such document.", body = ErrorBody))
)]
async fn read(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    Ok(Json(full(&v, document(&v, &id)?)))
}

#[derive(Deserialize, ToSchema)]
struct NewDocument {
    workspace: Option<Uuid>,
    title: String,
    /// Markdown.
    #[serde(default)]
    content: String,
    team: Option<String>,
    project: Option<String>,
    issue: Option<String>,
    #[serde(default)]
    template: bool,
}

#[utoipa::path(
    post, path = "/api/v1/documents", operation_id = "createDocument", tag = "documents",
    request_body = NewDocument,
    responses((status = 200, description = "The new document.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team, project or issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewDocument>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    if b.title.trim().is_empty() {
        return Err(ApiError::bad("a document needs a title"));
    }
    let issue = match &b.issue {
        Some(i) => {
            Some(resolve_issue(&v, i).ok_or_else(|| ApiError::not_found("issue not found"))?)
        }
        None => None,
    };
    let project = match &b.project {
        Some(p) => Some(find(&v, ModelKind::Project, "name", p, live)?.id),
        None => None,
    };
    let asked = match &b.team {
        Some(t) => Some(resolve_team(&v, t).ok_or_else(|| ApiError::not_found("team not found"))?),
        None => None,
    };
    // As in the app: an issue's document belongs to its team, a project's to its first team.
    let team = issue
        .as_ref()
        .and_then(|i| i.id_field("team_id"))
        .or(asked)
        .or_else(|| {
            v.of(ModelKind::ProjectTeam)
                .filter(|l| project.is_some() && l.id_field("project_id") == project)
                .min_by_key(|l| l.id)
                .and_then(|l| l.id_field("team_id"))
        });
    let id = Uuid::now_v7();
    let row = Document {
        id,
        team_id: team,
        project_id: project,
        issue_id: issue.map(|i| i.id),
        title: b.title.trim().to_string(),
        content: LoroBytes(markdown::from_markdown(&b.content)),
        creator_id: ctx.user_id,
        created_at: st.engine.clock.now_ms(),
        archived_at: None,
        is_template: b.template,
    };
    let op = Op::Insert {
        model: ModelKind::Document,
        id,
        fields: row.to_fields(),
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, id).await
}

#[derive(Deserialize, ToSchema)]
struct DocumentPatch {
    workspace: Option<Uuid>,
    title: Option<String>,
    /// Markdown that replaces the text.
    content: Option<String>,
    /// Project name or id, or "none".
    project: Option<String>,
}

#[utoipa::path(
    patch, path = "/api/v1/documents/{id}", operation_id = "updateDocument", tag = "documents",
    params(("id" = String, Path, description = "Document title or id.")),
    request_body = DocumentPatch,
    responses((status = 200, description = "The document.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such document or project.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<DocumentPatch>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let d = document(&v, &id)?;
    let mut fields = Fields::new();
    if let Some(title) = &b.title {
        if title.trim().is_empty() {
            return Err(ApiError::bad("a document needs a title"));
        }
        fields.insert("title".into(), Value::Str(title.trim().to_string()));
    }
    if let Some(p) = &b.project {
        let project = if p.eq_ignore_ascii_case("none") {
            Value::Null
        } else {
            Value::Id(find(&v, ModelKind::Project, "name", p, live)?.id)
        };
        fields.insert("project_id".into(), project);
    }
    let mut ops = vec![];
    if !fields.is_empty() {
        ops.push(Op::Update {
            model: ModelKind::Document,
            id: d.id,
            fields,
        });
    }
    if let Some(content) = &b.content {
        let current = match d.get("content") {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        };
        // What was read and sent back unchanged is not an edit.
        if markdown::markdown_of(&current) != *content {
            ops.push(Op::LoroUpdate {
                model: ModelKind::Document,
                id: d.id,
                field: "content".into(),
                update: markdown::replace_markdown(&current, content),
            });
        }
    }
    if !ops.is_empty() {
        run(&st, &ctx, ops).await?;
    }
    reply(&st, &ctx, d.id).await
}

#[derive(Deserialize, ToSchema)]
#[schema(as = DocumentArchiving)]
struct Putting {
    workspace: Option<Uuid>,
    /// Bring it back instead.
    #[serde(default)]
    restore: bool,
}

#[utoipa::path(
    post, path = "/api/v1/documents/{id}/archive", operation_id = "archiveDocument", tag = "documents",
    params(("id" = String, Path, description = "Document title or id.")),
    request_body = Putting,
    responses((status = 200, description = "The document.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such document.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn archive(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<Putting>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let id = document(&v, &id)?.id;
    let model = ModelKind::Document;
    let op = if b.restore {
        Op::Unarchive { model, id }
    } else {
        Op::Archive { model, id }
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &ctx, id).await
}
