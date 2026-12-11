//! Preview images: header sniffing, decode, disk cache, presigned GET, open in the system viewer.
//!
//! Owns: `image_dims`, `fetch_image`, `fixture_bytes`, `Tracklet::open_attachment|ensure_image`.
//! Not allowed: upload logic or rendering.
#[cfg(target_family = "wasm")]
use super::safety::safe_file_name;
#[cfg(not(target_family = "wasm"))]
use super::safety::{Handoff, save_download};
use super::state::*;
use crate::api_client::{ApiClient, rt};
use crate::app::Tracklet;
use crate::i18n;
use gpui::Context;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

/// Said when a file is only shown in the file manager.
#[cfg(not(target_family = "wasm"))]
const REVEALED: i18n::Msg = i18n::MAC_SERVICES_REVEALED;

/// Pixel size from the header of PNG, GIF, JPEG and WebP (VP8X / VP8 / VP8L) data.
pub fn image_dims(b: &[u8]) -> Option<(u32, u32)> {
    let be32 = |i: usize| {
        b.get(i..i + 4)
            .map(|x| u32::from_be_bytes(x.try_into().unwrap()))
    };
    let le16 = |i: usize| {
        b.get(i..i + 2)
            .map(|x| u16::from_le_bytes(x.try_into().unwrap()) as u32)
    };
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(16)?, be32(20)?));
    }
    if b.starts_with(b"GIF8") {
        return Some((le16(6)?, le16(8)?));
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let m = b[i + 1];
            if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
                let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
                let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
                return Some((w, h));
            }
            if m == 0xFF || m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) {
                i += 2;
                continue;
            }
            i += 2 + u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        }
        return None;
    }
    if b.len() > 30 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return match &b[12..16] {
            b"VP8X" => {
                let w = 1 + (b[24] as u32 | (b[25] as u32) << 8 | (b[26] as u32) << 16);
                let h = 1 + (b[27] as u32 | (b[28] as u32) << 8 | (b[29] as u32) << 16);
                Some((w, h))
            }
            b"VP8 " => Some((le16(26)? & 0x3fff, le16(28)? & 0x3fff)),
            b"VP8L" => {
                let v = u32::from_le_bytes(b[21..25].try_into().ok()?);
                Some(((v & 0x3fff) + 1, ((v >> 14) & 0x3fff) + 1))
            }
            _ => None,
        };
    }
    None
}

pub(crate) fn image_format(b: &[u8]) -> Option<gpui::ImageFormat> {
    use gpui::ImageFormat as F;
    Some(if b.starts_with(b"\x89PNG") {
        F::Png
    } else if b.starts_with(&[0xFF, 0xD8]) {
        F::Jpeg
    } else if b.starts_with(b"GIF8") {
        F::Gif
    } else if b.len() > 12 && &b[8..12] == b"WEBP" {
        F::Webp
    } else {
        return None;
    })
}

/// Bytes bundled with the binary for fixture rows (no network in captures).
pub(super) fn fixture_bytes(key: &str) -> Option<&'static [u8]> {
    match key {
        "fixtures/mockup.png" => Some(include_bytes!("../../../assets/fixture-attachment.png")),
        _ => None,
    }
}

fn cache_path(id: Uuid) -> Option<PathBuf> {
    Some(
        crate::services::paths::cache_root()?
            .join("attachments")
            .join(id.to_string()),
    )
}

pub(super) fn ready(bytes: Vec<u8>) -> ImgState {
    match (image_format(&bytes), image_dims(&bytes)) {
        (Some(f), Some(d)) => ImgState::Ready(Arc::new(gpui::Image::from_bytes(f, bytes)), d),
        _ => ImgState::Failed,
    }
}

/// Remember the state of an attachment's picture; a decoded one can also show in rich text.
pub(super) fn keep_image(id: Uuid, state: ImgState, cx: &mut gpui::App) {
    if let ImgState::Ready(image, (width, height)) = &state {
        let picture = ui::input::Picture {
            image: image.clone(),
            width: *width,
            height: *height,
        };
        ui::input::set_rich_image(cx, id, picture);
    }
    global(cx).images.insert(id, state);
}

/// Presigned GET (or the disk cache), then decode into an image.
pub(crate) async fn fetch_image(api: ApiClient, id: Uuid) -> Result<Vec<u8>, String> {
    if let Some(p) = cache_path(id)
        && let Ok(b) = crate::platform::async_fs::read(&p).await
    {
        return Ok(b);
    }
    let url = api.attachment_url(id).await?;
    let bytes = reqwest::get(&url)
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("download failed: {e}"))?
        .bytes()
        .await
        .map_err(|e| e.to_string())?
        .to_vec();
    if let Some(p) = cache_path(id) {
        if let Some(d) = p.parent() {
            let _ = crate::platform::async_fs::create_dir_all(d).await;
        }
        let _ = crate::platform::async_fs::write(&p, &bytes).await;
    }
    Ok(bytes)
}

impl Tracklet {
    /// Fetch the file and hand it to the browser as a download.
    #[cfg(target_family = "wasm")]
    pub fn open_attachment(&mut self, row: AttRow, cx: &mut Context<Self>) {
        let api = ApiClient::from_sync(&self.sync);
        cx.spawn(async move |this, cx| {
            let saved = fetch_image(api, row.id).await.and_then(|bytes| {
                let name = safe_file_name(&row.name);
                let mime = crate::services::attach::content_type_for(&name)
                    .unwrap_or("application/octet-stream");
                crate::platform::download(&name, mime, &bytes)
            });
            if let Err(e) = saved {
                let _ = this.update(cx, |t, cx| {
                    t.toasts.push((e, web_time::Instant::now()));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Download into the cache under a cleaned file name, then open a document or picture in its
    /// viewer and only show anything else in the file manager.
    #[cfg(not(target_family = "wasm"))]
    pub fn open_attachment(&mut self, row: AttRow, cx: &mut Context<Self>) {
        let api = ApiClient::from_sync(&self.sync);
        let fixture = fixture_bytes(&row.key);
        cx.spawn(async move |this, cx| {
            let r = rt()
                .spawn(async move {
                    let bytes = match fixture {
                        Some(b) => b.to_vec(),
                        None => fetch_image(api, row.id).await?,
                    };
                    let dir = cache_path(row.id)
                        .and_then(|p| p.parent().map(|d| d.join("open").join(row.id.to_string())))
                        .ok_or("no cache dir")?;
                    tokio::task::spawn_blocking(move || save_download(&dir, &row.name, &bytes))
                        .await
                        .map_err(|e| e.to_string())?
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let note = match r {
                Ok((path, Handoff::Open)) => {
                    open_with_system(&path);
                    return;
                }
                Ok((path, Handoff::Reveal)) => {
                    reveal(&path);
                    i18n::t(REVEALED).to_string()
                }
                Err(e) => i18n::fill(i18n::t(i18n::MAC_SERVICES_COULD_NOT_OPEN), "error", e),
            };
            let _ = this.update(cx, |t, cx| {
                t.toasts.push((note, web_time::Instant::now()));
                cx.notify();
            });
        })
        .detach();
    }

    /// Start loading a preview unless it is cached in memory already.
    pub(super) fn ensure_image(&self, row: &AttRow, cx: &mut Context<Self>) {
        let id = row.id;
        if global(cx).images.contains_key(&id) {
            return;
        }
        if let Some(b) = fixture_bytes(&row.key) {
            keep_image(id, ready(b.to_vec()), cx);
            return;
        }
        global(cx).images.insert(id, ImgState::Loading);
        let api = ApiClient::from_sync(&self.sync);
        cx.spawn(async move |this, cx| {
            let r = rt().spawn(fetch_image(api, id)).await;
            let st = match r {
                Ok(Ok(b)) => ready(b),
                _ => ImgState::Failed,
            };
            let _ = this.update(cx, |_, cx| {
                keep_image(id, st, cx);
                cx.notify();
            });
        })
        .detach();
    }

    // ------------------------------------------------------------------ rendering
}

#[cfg(target_os = "macos")]
fn open_with_system(path: &Path) {
    // `-g`: do not bring the viewer to the foreground over whatever the user is doing.
    let _ = std::process::Command::new("open")
        .arg("-g")
        .arg(path)
        .spawn();
}
#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
fn open_with_system(path: &Path) {
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

/// Show the file in the Finder, in front: the person has to see where it went.
#[cfg(target_os = "macos")]
fn reveal(path: &Path) {
    let _ = std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn();
}
#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
fn reveal(path: &Path) {
    if let Some(folder) = path.parent() {
        open_with_system(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dims_png_and_fixture() {
        let b = include_bytes!("../../../assets/fixture-attachment.png");
        assert_eq!(image_dims(b), Some((880, 520)));
        assert!(matches!(ready(b.to_vec()), ImgState::Ready(..)));
    }

    #[test]
    fn dims_gif_and_jpeg() {
        let gif = b"GIF89a\x10\x00\x20\x00\x00\x00\x00";
        assert_eq!(image_dims(gif), Some((16, 32)));
        // SOI, APP0 (len 4), SOF0: len 11, precision 8, h=0x0102, w=0x0304
        let jpg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x01,
            0x02, 0x03, 0x04, 0x01,
        ];
        assert_eq!(image_dims(&jpg), Some((0x0304, 0x0102)));
        assert_eq!(image_dims(b"nope"), None);
    }
}
