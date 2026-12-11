//! Attached files: a browser follows a link, so the download is a redirect to a short-lived
//! signed address (`attachments`, which checks access again when it is used).
//!
//! Owns: `GET /api/web/workspaces/{ws}/attachments/{attachment}`.
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{attachments, error::*, state::AppState};
use axum::{extract::Path, http::HeaderMap, response::Redirect};
use model::ModelKind;
use serde::Deserialize;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(download))
}

#[derive(Deserialize)]
struct FilePath {
    attachment: Uuid,
}

/// Download an attached file.
#[utoipa::path(get, path = "/workspaces/{ws}/attachments/{attachment}", operation_id = "downloadAttachment",
    params(("ws" = Uuid, Path), ("attachment" = Uuid, Path)),
    responses((status = 307, description = "To the file"), (status = 404, body = ErrorBody)))]
async fn download(
    ws: Workspace,
    headers: HeaderMap,
    Path(p): Path<FilePath>,
) -> ApiResult<Redirect> {
    if ws.hides(ModelKind::Attachment, p.attachment) {
        return Err(ApiError::not_found("attachment not found"));
    }
    let link =
        attachments::signed_download(ws.state(), &ws.auth, ws.id(), p.attachment, &headers).await?;
    Ok(Redirect::temporary(&link.url))
}
