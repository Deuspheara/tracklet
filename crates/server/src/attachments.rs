//! Attachments: upload and download of the files stored next to snapshots.
//!
//! A client asks for an upload link (authorised by team membership on the issue), sends the bytes,
//! then inserts the `Attachment` row through normal sync. Download links are authorised from the
//! synced row, and only for keys under the caller's own workspace/issue prefix, so a forged row
//! cannot be used to read another tenant's objects. Both links point here, not at the object
//! store: every use checks the issuing token and its access again (`attachment_links.rs`).
//! Owns: the four `/api/attachments` routes, limits and the content-type allow-list.
//! Not allowed: handing out object store URLs.
use crate::{
    attachment_links::{Link, base_url},
    billing,
    error::*,
    snapshots::Blobs,
    state::*,
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use model::*;
use object_store::{
    Attribute, Attributes, ObjectStore, ObjectStoreExt, PutOptions, path::Path as OPath,
};
use serde::Deserialize;
use serde_json::{Value as J, json};
use std::sync::Arc;
use sync_server::Store;
use uuid::Uuid;

/// Largest accepted attachment.
pub const MAX_BYTES: i64 = 25 * 1024 * 1024;
pub const PUT_TTL_SECS: u64 = 600;
pub const GET_TTL_SECS: u64 = 300;

const ALLOWED: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/heic",
    "application/pdf",
    "text/plain",
    "text/markdown",
    "text/csv",
    "application/json",
    "application/zip",
    "application/gzip",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "video/mp4",
    "video/quicktime",
    "video/webm",
    "audio/mpeg",
    "audio/wav",
];

pub fn content_type_allowed(ct: &str) -> bool {
    let base = ct.split(';').next().unwrap_or("").trim().to_lowercase();
    ALLOWED.contains(&base.as_str())
}

/// Keep `[A-Za-z0-9._-]`, replace the rest with `_`, strip leading dots, cap the length
/// (keeping the extension).
pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut s: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    s = s.trim_start_matches('.').to_string();
    if s.is_empty() {
        s = "file".into();
    }
    if s.len() > 100 {
        let ext = s.rsplit_once('.').map(|(_, e)| e.to_string());
        match ext {
            Some(e) if e.len() <= 10 => s = format!("{}.{e}", &s[..90]),
            _ => s.truncate(100),
        }
    }
    s
}

pub use model::attachment_key_prefix as key_prefix;

/// Whether the file at `key` may be listed under `issue`: uploaded to it, or to an issue marked
/// (possibly through others) as its duplicate. Anything else is a forged row.
async fn listed_where_it_belongs(
    st: &AppState,
    ws: Uuid,
    key: &str,
    issue: Uuid,
) -> ApiResult<bool> {
    let Some(home) = attachment_home(ws, key) else {
        return Ok(false);
    };
    let mut seen = vec![home];
    let mut next = vec![home];
    while let Some(at) = next.pop() {
        if at == issue {
            return Ok(true);
        }
        let marks = st
            .store
            .by_index(ws, ModelKind::IssueRelation, "issue_id", at)
            .await?;
        for mark in marks {
            if mark.int("kind") == RELATION_DUPLICATE
                && let Some(original) = mark.id_field("related_issue_id")
                && !seen.contains(&original)
                && seen.len() < 32
            {
                seen.push(original);
                next.push(original);
            }
        }
    }
    Ok(false)
}

/// Asking for an upload link, which the browser app mounts under its own path.
pub(crate) fn presign_routes() -> Router<AppState> {
    Router::new().route("/attachments/presign", post(presign))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/attachments/presign", post(presign))
        .route("/api/attachments/upload", put(upload))
        .route("/api/attachments/{id}/url", get(download_url))
        .route("/api/attachments/{id}/content", get(content))
}

fn blobs(st: &AppState) -> ApiResult<Arc<Blobs>> {
    st.blobs
        .clone()
        .ok_or_else(|| ApiError::not_found("attachments are not configured"))
}

/// The team of `issue`, if `a` may attach files to it now.
async fn writable_issue(st: &AppState, a: &Authed, ws: Uuid, issue: Uuid) -> ApiResult<Uuid> {
    let ctx = st.ctx_for(a, ws).await?;
    if !ctx.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("token cannot write"));
    }
    let row = st
        .store
        .get(ws, ModelKind::Issue, issue)
        .await?
        .ok_or_else(|| ApiError::not_found("issue not found"))?;
    let team = row
        .id_field("team_id")
        .ok_or_else(|| ApiError::not_found("issue not found"))?;
    if !st.engine.principal(&ctx).await?.groups.contains(&team) {
        // Same answer as a missing issue: do not reveal rows of other teams.
        return Err(ApiError::not_found("issue not found"));
    }
    Ok(team)
}

/// The attachment row and its object key, if `a` may read it now.
pub(crate) async fn readable_attachment(
    st: &AppState,
    a: &Authed,
    ws: Uuid,
    id: Uuid,
) -> ApiResult<(Row, String)> {
    let ctx = st.ctx_for(a, ws).await?;
    if !ctx.scopes.has(sync_server::Scope::Read) {
        return Err(ApiError::forbidden("token cannot read"));
    }
    let row = st
        .store
        .get(ws, ModelKind::Attachment, id)
        .await?
        .ok_or_else(|| ApiError::not_found("attachment not found"))?;
    let p = st.engine.principal(&ctx).await?;
    if !row.groups.iter().any(|g| p.groups.contains(g)) {
        return Err(ApiError::not_found("attachment not found"));
    }
    let key = row.str("s3_key").to_string();
    let issue = row.id_field("issue_id").unwrap_or_default();
    if !listed_where_it_belongs(st, ws, &key, issue).await? {
        return Err(ApiError::not_found("attachment has no stored file"));
    }
    Ok((row, key))
}

#[derive(Deserialize)]
struct PresignBody {
    workspace: Uuid,
    issue_id: Uuid,
    filename: String,
    size: i64,
    content_type: String,
}

fn check_limits(size: i64, content_type: &str) -> ApiResult<()> {
    if size <= 0 {
        return Err(ApiError::bad("empty files cannot be attached"));
    }
    if size > MAX_BYTES {
        return Err(ApiError(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("attachments are limited to {} MB", MAX_BYTES / 1024 / 1024),
        ));
    }
    if !content_type_allowed(content_type) {
        return Err(ApiError(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("content type `{content_type}` is not allowed"),
        ));
    }
    Ok(())
}

fn storage_full() -> ApiError {
    ApiError(StatusCode::PAYLOAD_TOO_LARGE, billing::STORAGE_FULL.into())
}

/// What an upload link allows: this key, for this issue, with exactly this size and type.
fn upload_subject(issue: Uuid, key: &str, size: i64, content_type: &str) -> String {
    format!("PUT\n{issue}\n{key}\n{size}\n{content_type}")
}

fn download_subject(id: Uuid) -> String {
    format!("GET\n{id}")
}

fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

async fn presign(
    State(st): State<AppState>,
    a: Authed,
    headers: HeaderMap,
    Json(b): Json<PresignBody>,
) -> ApiResult<Json<J>> {
    // Authorise before saying anything about the file.
    let ctx = st.ctx_for(&a, b.workspace).await?;
    if !ctx.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("token cannot write"));
    }
    check_limits(b.size, &b.content_type)?;
    // The row would be refused later; saying so now leaves no unlisted file behind.
    if !model::is_plain_file_name(&b.filename) {
        return Err(ApiError::bad(model::PLAIN_FILE_NAME));
    }
    blobs(&st)?;
    let team = writable_issue(&st, &a, b.workspace, b.issue_id).await?;
    let (used, limit) = billing::storage(&st, a.account_id).await?;
    if limit.is_some_and(|limit| used.saturating_add(b.size) > limit) {
        return Err(storage_full());
    }
    let name = sanitize_filename(&b.filename);
    let key = format!(
        "{}{}-{name}",
        key_prefix(b.workspace, b.issue_id),
        Uuid::now_v7()
    );
    let subject = upload_subject(b.issue_id, &key, b.size, &b.content_type);
    let url = format!(
        "{}/api/attachments/upload?issue={}&key={}&size={}&type={}&{}",
        base_url(&headers, &st.cfg.public_url),
        b.issue_id,
        encode(&key),
        b.size,
        encode(&b.content_type),
        Link::sign(&st, &a, b.workspace, PUT_TTL_SECS, &subject),
    );
    Ok(Json(json!({
        "url": url,
        "s3_key": key,
        "team_id": team,
        "expires_in": PUT_TTL_SECS,
        "headers": { "content-type": b.content_type },
        "max_bytes": MAX_BYTES,
    })))
}

#[derive(Deserialize)]
struct UploadQuery {
    issue: Uuid,
    key: String,
    size: i64,
    #[serde(rename = "type")]
    content_type: String,
}

async fn upload(
    State(st): State<AppState>,
    Query(link): Query<Link>,
    Query(q): Query<UploadQuery>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    // Everything is checked before a byte of the body is read.
    let subject = upload_subject(q.issue, &q.key, q.size, &q.content_type);
    let a = link.check(&st, &subject).await?;
    writable_issue(&st, &a, link.workspace, q.issue).await?;
    check_limits(q.size, &q.content_type)?;
    let blobs = blobs(&st)?;
    let sent_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    if sent_type != Some(q.content_type.as_str()) {
        return Err(ApiError::bad(
            "the content type differs from the announced one",
        ));
    }
    let wrong_size = || ApiError::bad("the file size differs from the announced one");
    let bytes = axum::body::to_bytes(body, q.size as usize)
        .await
        .map_err(|_| wrong_size())?;
    if bytes.len() as i64 != q.size {
        return Err(wrong_size());
    }
    let mut attributes = Attributes::new();
    attributes.insert(Attribute::ContentType, q.content_type.into());
    let options = PutOptions {
        attributes,
        ..Default::default()
    };
    // Counted first, so that parallel uploads cannot pass the quota together.
    let counted = billing::keep_file(&st, link.workspace, a.account_id, &q.key, q.size)
        .await?
        .ok_or_else(storage_full)?;
    let stored = blobs
        .s3
        .put_opts(&OPath::from(q.key.as_str()), bytes.into(), options)
        .await;
    if let Err(e) = stored {
        if counted {
            billing::forget_file(&st, &q.key).await?;
        }
        return Err(ApiError::internal(e));
    }
    Ok(StatusCode::OK)
}

#[derive(Deserialize, Default)]
struct WsQuery {
    workspace: Option<Uuid>,
}

async fn download_url(
    State(st): State<AppState>,
    a: Authed,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(q): Query<WsQuery>,
) -> ApiResult<Json<J>> {
    let ws = q
        .workspace
        .or(a.workspace_lock)
        .ok_or_else(|| ApiError::bad("`workspace` is required"))?;
    let link = signed_download(&st, &a, ws, id, &headers).await?;
    Ok(Json(json!({
        "url": link.url,
        "filename": link.row.str("filename"),
        "content_type": link.row.str("content_type"),
        "size": link.row.int("size"),
        "expires_in": GET_TTL_SECS,
    })))
}

/// A short-lived address of a stored file, and its row.
pub(crate) struct Download {
    pub url: String,
    pub row: Row,
}

/// A download link for attachment `id`, if `a` may read it now.
pub(crate) async fn signed_download(
    st: &AppState,
    a: &Authed,
    ws: Uuid,
    id: Uuid,
    headers: &HeaderMap,
) -> ApiResult<Download> {
    blobs(st)?;
    let (row, _) = readable_attachment(st, a, ws, id).await?;
    let url = format!(
        "{}/api/attachments/{id}/content?{}",
        base_url(headers, &st.cfg.public_url),
        Link::sign(st, a, ws, GET_TTL_SECS, &download_subject(id)),
    );
    Ok(Download { url, row })
}

async fn content(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Query(link): Query<Link>,
) -> ApiResult<Response> {
    let a = link.check(&st, &download_subject(id)).await?;
    let blobs = blobs(&st)?;
    let (row, key) = readable_attachment(&st, &a, link.workspace, id).await?;
    let object = match blobs.s3.get(&OPath::from(key.as_str())).await {
        Err(object_store::Error::NotFound { .. }) => {
            return Err(ApiError::not_found("attachment has no stored file"));
        }
        r => r.map_err(ApiError::internal)?,
    };
    // Uploaded content is served from the API's own origin: never let a browser run it.
    let declared = row.str("content_type");
    let content_type = if content_type_allowed(declared) {
        declared
    } else {
        "application/octet-stream"
    };
    let length = object.meta.size;
    let disposition = format!(
        "attachment; filename=\"{}\"",
        sanitize_filename(row.str("filename"))
    );
    let headers = [
        (header::CONTENT_TYPE, content_type.to_string()),
        (header::CONTENT_LENGTH, length.to_string()),
        (header::CONTENT_DISPOSITION, disposition),
        (header::CACHE_CONTROL, "private, no-store".to_string()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        (header::CONTENT_SECURITY_POLICY, "sandbox".to_string()),
    ];
    Ok((headers, Body::from_stream(object.into_stream())).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sanitize() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("my file (1).PNG"), "my_file__1_.PNG");
        assert_eq!(sanitize_filename(".hidden"), "hidden");
        assert_eq!(sanitize_filename(""), "file");
        let long = format!("{}.png", "a".repeat(300));
        let s = sanitize_filename(&long);
        assert!(s.len() <= 100 && s.ends_with(".png"));
    }
    #[test]
    fn allow() {
        assert!(content_type_allowed("image/png"));
        assert!(content_type_allowed("Text/Plain; charset=utf-8"));
        assert!(!content_type_allowed("text/html"));
        assert!(!content_type_allowed("image/svg+xml"));
    }
}
