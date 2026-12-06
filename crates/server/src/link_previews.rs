//! Link previews for the desktop app (TRK-234): the same answers as the web API's
//! (`web::previews`), for a bearer token as the desktop holds one. The web API takes only an
//! installed app's token, and the desktop's session is not one; these routes sit beside
//! `/api/attachments`, which it already calls the same way.
//!
//! Owns: `GET /api/link-preview?workspace=&url=` and
//! `GET /api/link-previews/{id}/thumbnail?workspace=`.
//! Not allowed: deciding what a link previews as (`previews`).
use crate::{error::*, previews, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/link-preview", get(link_preview))
        .route("/api/link-previews/{id}/thumbnail", get(thumbnail))
}

#[derive(Deserialize)]
struct LinkQuery {
    workspace: Option<Uuid>,
    /// The link, as written.
    url: String,
}

#[derive(Deserialize)]
struct WsQuery {
    workspace: Option<Uuid>,
}

/// The workspace asked about and the person asking, once they may read it: a member, with a
/// token that reads (`AppState::ctx_for` refuses anyone else).
async fn reader(st: &AppState, a: &Authed, workspace: Option<Uuid>) -> ApiResult<(Uuid, Uuid)> {
    let ws = workspace
        .or(a.workspace_lock)
        .ok_or_else(|| ApiError::bad("`workspace` is required"))?;
    let ctx = st.ctx_for(a, ws).await?;
    if !ctx.scopes.has(sync_server::Scope::Read) {
        return Err(ApiError::forbidden("token cannot read"));
    }
    Ok((ws, ctx.user_id))
}

/// `{"preview": …}`, or `{"preview": null}` for a plain link (as `GET /api/web/…/link-preview`).
async fn link_preview(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<LinkQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let (ws, user) = reader(&st, &a, q.workspace).await?;
    let preview = previews::look_up(&st, ws, user, &q.url).await?;
    Ok(Json(json!({ "preview": preview })))
}

/// The thumbnail of a preview, fetched from its provider by this server.
async fn thumbnail(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<Uuid>,
    Query(q): Query<WsQuery>,
) -> ApiResult<Response> {
    let (ws, user) = reader(&st, &a, q.workspace).await?;
    let (kind, body) = previews::thumbnail(&st, ws, user, id).await?;
    Ok((
        [
            (header::CONTENT_TYPE, kind),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'".into()),
            (header::CACHE_CONTROL, "private, max-age=86400".into()),
        ],
        body,
    )
        .into_response())
}
