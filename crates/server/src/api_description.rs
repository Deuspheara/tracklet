//! The history of an issue's description (TRK-209) in the public API: its versions, and one
//! version's text with what changed from the one before.
//!
//! Owns: `routes`, `ordered`, `counts_of`, `find_version`, `versions_json`. Entry point: `routes`
//! (merged by `lib.rs`); the helpers are shared with the web issue page (`web::issues`).
//! Reads only: versions are written by the sync engine when a description changes.
use crate::api::{View, Ws, resolve_issue};
use crate::api_doc::ErrorBody;
use crate::api_planning::context;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use model::*;
use serde_json::{Value as J, json};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/issues/{id}/description-versions",
            get(list_versions),
        )
        .route(
            "/api/v1/issues/{id}/description-versions/{version}",
            get(get_version),
        )
}

/// `rows` (one issue's versions) oldest first.
pub(crate) fn ordered<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<&'a Row> {
    let mut rows: Vec<&Row> = rows.collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    rows
}

/// Lines added and removed by version `at` of `rows` (oldest first) since the one before it.
pub(crate) fn counts_of(rows: &[&Row], at: usize) -> (usize, usize) {
    let before = at.checked_sub(1).map_or("", |b| rows[b].str("text"));
    text_diff::counts(&text_diff::line_diff(before, rows[at].str("text")))
}

/// Where in `rows` (oldest first) `wanted` is: its number (1 is the oldest kept), "latest", or
/// its id.
pub(crate) fn find_version(rows: &[&Row], wanted: &str) -> Option<usize> {
    if wanted.eq_ignore_ascii_case("latest") {
        return rows.len().checked_sub(1);
    }
    if let Ok(n) = wanted.parse::<usize>() {
        return (1..=rows.len()).contains(&n).then(|| n - 1);
    }
    let id = Uuid::parse_str(wanted).ok()?;
    rows.iter().position(|r| r.id == id)
}

fn by(v: &View, row: &Row) -> J {
    let author = row.id_field("author_id");
    let person = author.and_then(|u| v.get(ModelKind::User, u));
    json!({
        "id": author,
        "name": person.map(|p| p.str("name")),
        "is_agent": person.is_some_and(|p| p.int("kind") == USER_AGENT),
    })
}

fn entry(v: &View, rows: &[&Row], at: usize) -> J {
    let (added, removed) = counts_of(rows, at);
    let row = rows[at];
    json!({
        "number": at + 1,
        "id": row.id,
        "by": by(v, row),
        "created_at": row.int("created_at"),
        "updated_at": row.int("updated_at"),
        "added": added,
        "removed": removed,
    })
}

/// The versions of `issue`, newest first, without their text.
pub(crate) fn versions_json(v: &View, issue: Uuid) -> Vec<J> {
    let rows = ordered(
        v.of(ModelKind::IssueDescriptionVersion)
            .filter(|r| r.id_field("issue_id") == Some(issue)),
    );
    (0..rows.len())
        .rev()
        .map(|at| entry(v, &rows, at))
        .collect()
}

#[utoipa::path(
    get, path = "/api/v1/issues/{id}/description-versions", operation_id = "listDescriptionVersions", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), Ws),
    responses((status = 200, description = "`versions` of the issue's description, newest first, at most 50: each `{number, id, by: {id, name, is_agent}, created_at, updated_at, added, removed}`, `number` 1 being the oldest kept, `added` and `removed` counting the lines changed since the version before. A version is one person's stretch of edits; an issue never edited has none.", body = Object),
        (status = 400, description = "A missing workspace.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody))
)]
pub(crate) async fn list_versions(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    Ok(Json(json!({ "versions": versions_json(&v, issue.id) })))
}

#[utoipa::path(
    get, path = "/api/v1/issues/{id}/description-versions/{version}", operation_id = "getDescriptionVersion", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."),
        ("version" = String, Path, description = "The version's number (1 is the oldest kept), `latest`, or its id."), Ws),
    responses((status = 200, description = "The version as `listDescriptionVersions` lists it, with its `text` (markdown) and `diff`: a unified diff from the version before (from nothing for the first).", body = Object),
        (status = 400, description = "A missing workspace.", body = ErrorBody),
        (status = 404, description = "No such issue or version.", body = ErrorBody))
)]
pub(crate) async fn get_version(
    State(st): State<AppState>,
    a: Authed,
    Path((id, version)): Path<(String, String)>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (_, v) = context(&st, &a, q.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let rows = ordered(
        v.of(ModelKind::IssueDescriptionVersion)
            .filter(|r| r.id_field("issue_id") == Some(issue.id)),
    );
    let at = find_version(&rows, &version)
        .ok_or_else(|| ApiError::not_found("no such version of the description"))?;
    let before = at.checked_sub(1).map_or("", |b| rows[b].str("text"));
    let text = rows[at].str("text");
    let mut out = entry(&v, &rows, at);
    out["text"] = json!(text);
    out["diff"] = json!(text_diff::unified(before, text));
    Ok(Json(out))
}
