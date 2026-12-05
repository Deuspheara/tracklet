//! Link previews for the screens that show links (`previews`, TRK-183): a member asks about a link
//! and gets its title, author and kind, then its thumbnail through this server.
//!
//! Owns: `GET /api/web/workspaces/{ws}/link-preview` and
//! `GET /api/web/workspaces/{ws}/link-previews/{id}/thumbnail`.
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{error::*, previews, state::AppState};
use axum::{
    Json,
    extract::{Path, Query},
    http::header,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(link_preview))
        .routes(routes!(thumbnail))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LinkQuery {
    /// The link, as written.
    url: String,
}

#[derive(Serialize, ToSchema)]
pub struct LinkPreviewAnswer {
    /// Absent: show the plain link (not an allow-listed provider, previews off, or nothing the
    /// provider would say, as of a private file).
    pub preview: Option<previews::Preview>,
}

/// The preview of a link to Figma, Loom, YouTube, Vimeo or Miro.
#[utoipa::path(get, path = "/workspaces/{ws}/link-preview", operation_id = "linkPreview",
    params(("ws" = Uuid, Path), LinkQuery),
    responses((status = 200, body = LinkPreviewAnswer), (status = 403, body = ErrorBody),
        (status = 429, body = ErrorBody)))]
async fn link_preview(
    ws: Workspace,
    Query(q): Query<LinkQuery>,
) -> ApiResult<Json<LinkPreviewAnswer>> {
    let preview = previews::look_up(ws.state(), ws.id(), ws.user_id(), &q.url).await?;
    Ok(Json(LinkPreviewAnswer { preview }))
}

#[derive(Deserialize)]
struct ThumbnailPath {
    id: Uuid,
}

/// The thumbnail of a preview, fetched from its provider by this server.
#[utoipa::path(get, path = "/workspaces/{ws}/link-previews/{id}/thumbnail", operation_id = "linkPreviewThumbnail",
    params(("ws" = Uuid, Path), ("id" = Uuid, Path)),
    responses((status = 200, description = "The image (PNG, JPEG, WebP or GIF)"),
        (status = 404, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn thumbnail(ws: Workspace, Path(p): Path<ThumbnailPath>) -> ApiResult<Response> {
    let (kind, body) = previews::thumbnail(ws.state(), ws.id(), ws.user_id(), p.id).await?;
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
