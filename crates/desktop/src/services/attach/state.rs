//! Attachment data types: uploads in flight, preview states, the `AttachUi` global, content types.
//!
//! Owns: `Source`, `Upload`, `ImgState`, `AttachUi`, `AttRow`, `Ev`, `content_type_for`.
//! Not allowed: network or rendering.
use gpui::{App, Global};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

/// Mirrors the server limit (`server::attachments::MAX_BYTES`).
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

/// Where an upload's bytes come from (kept so a failed upload can be retried).
#[derive(Clone)]
pub enum Source {
    Path(PathBuf),
    Bytes(Arc<Vec<u8>>),
}

#[derive(Clone)]
pub struct Upload {
    pub id: Uuid,
    pub issue: Uuid,
    pub name: String,
    pub content_type: String,
    pub size: i64,
    pub progress: f32,
    pub error: Option<String>,
    pub source: Source,
}

#[derive(Clone)]
pub enum ImgState {
    Loading,
    Ready(Arc<gpui::Image>, (u32, u32)),
    Failed,
}

/// App-wide attachment state (a gpui global, so it needs no field on `Tracklet`).
#[derive(Default)]
pub struct AttachUi {
    pub uploads: Vec<Upload>,
    pub images: HashMap<Uuid, ImgState>,
}
impl Global for AttachUi {}

/// One synced attachment as the detail view reads it from the pool.
#[derive(Clone)]
pub struct AttRow {
    pub id: Uuid,
    pub name: String,
    pub size: i64,
    pub content_type: String,
    pub key: String,
}

impl AttRow {
    pub fn from_record(r: &model::Row) -> Self {
        AttRow {
            id: r.id,
            name: r.str("filename").to_string(),
            size: r.int("size"),
            content_type: r.str("content_type").to_string(),
            key: r.str("s3_key").to_string(),
        }
    }
}

/// A file chosen for an issue that does not exist yet (the new-issue modal).
#[derive(Clone)]
pub struct NewFile {
    pub name: String,
    pub size: i64,
    pub source: Source,
    pub thumbnail: Option<Arc<gpui::Image>>,
}

pub(super) enum Ev {
    Progress(f32),
    Done(Result<(String, Option<Uuid>), String>),
}

/// Content type from a file extension (`None` for unsupported types).
pub fn content_type_for(name: &str) -> Option<&'static str> {
    let ext = Path::new(name).extension()?.to_str()?.to_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => return None,
    })
}

pub(super) fn global(cx: &mut App) -> &mut AttachUi {
    cx.default_global::<AttachUi>()
}

pub(super) fn now_secs() -> i64 {
    sync_client::runtime::now_ms() / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_types() {
        assert_eq!(content_type_for("a.PNG"), Some("image/png"));
        assert_eq!(content_type_for("a.exe"), None);
        assert_eq!(content_type_for("noext"), None);
    }
}
