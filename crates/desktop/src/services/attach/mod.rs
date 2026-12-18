//! Attachments on the desktop: pick / drop / paste, presigned upload with progress, optimistic
//! `Attachment` row on completion, failure and retry, and cached image previews.
//!
//! Flow: bytes are read, `POST /api/attachments/presign` returns a presigned PUT url (see
//! `crates/server/src/attachments.rs`), the bytes are streamed straight to object storage with
//! progress events, then the `Attachment` row is inserted through `Tracklet::mutate` so it syncs
//! like any other change. Until then the upload is a local pending card. Previews are fetched
//! through presigned GETs and kept in memory and on disk (`<cache>/tracklet/attachments/<id>`).
//!
//! Owns: `state` (types, `AttachUi` global), `upload` (intake, presigned PUT, retry), `cache`
//! (image decode, disk cache, open), `safety` (names and kinds of downloaded files), `section` (attachments strip render).
//! Entry points: `Tracklet::attach_paths`, `attachment_section`, `attach_drop_target`.
mod cache;
mod new_files;
mod safety;
mod section;
mod state;
mod upload;

#[allow(unused_imports)]
pub use cache::image_dims;
pub(crate) use cache::{fetch_image, image_format};
pub(crate) use safety::safe_file_name;
#[cfg(not(target_family = "wasm"))]
pub(crate) use safety::save_download;
pub use state::*;
