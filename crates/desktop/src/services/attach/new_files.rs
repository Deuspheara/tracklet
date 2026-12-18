//! Files of an issue being written: chosen or dropped in the new-issue modal, sent once it is
//! created.
//! Owns: `Tracklet::{pick_new_files, add_new_files, remove_new_file}`.
//! Not allowed: rendering.
use super::cache::ready;
use super::state::*;
use crate::app::Tracklet;
use crate::i18n;
use gpui::Context;
use std::path::PathBuf;
#[cfg(target_family = "wasm")]
use std::sync::Arc;
use web_time::Instant;

fn new_file(name: String, size: usize, source: Source, bytes: Option<Vec<u8>>) -> NewFile {
    let picture = content_type_for(&name).is_some_and(ui::has_thumbnail) && size <= MAX_BYTES;
    let thumbnail = match bytes.filter(|_| picture).map(ready) {
        Some(ImgState::Ready(image, _)) => Some(image),
        _ => None,
    };
    NewFile {
        name,
        size: size as i64,
        source,
        thumbnail,
    }
}

impl Tracklet {
    /// Native file picker.
    #[cfg(not(target_family = "wasm"))]
    pub fn pick_new_files(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(i18n::t(i18n::MAC_SERVICES_ATTACH).into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let _ = this.update(cx, |t, cx| t.add_new_files(paths, cx));
            }
        })
        .detach();
    }

    /// The browser's file picker.
    #[cfg(target_family = "wasm")]
    pub fn pick_new_files(&mut self, cx: &mut Context<Self>) {
        let picked = crate::platform::pick_files("", true);
        cx.spawn(async move |this, cx| {
            let files = picked.await;
            let _ = this.update(cx, |t, cx| {
                let Some(c) = &mut t.create else { return };
                for f in files {
                    let bytes = Some(f.bytes.clone());
                    let source = Source::Bytes(Arc::new(f.bytes));
                    c.files.push(new_file(f.name, f.size, source, bytes));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_new_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for p in paths {
            if p.is_dir() {
                let why = i18n::t(i18n::MAC_SERVICES_FOLDERS_CANNOT_BE_ATTACHED);
                self.toasts.push((why.into(), Instant::now()));
                continue;
            }
            let Some(c) = &mut self.create else { return };
            let name = p
                .file_name()
                .map_or("file".into(), |n| n.to_string_lossy().to_string());
            let size = std::fs::metadata(&p).map_or(0, |m| m.len() as usize);
            #[cfg(not(target_family = "wasm"))]
            let bytes = (size <= MAX_BYTES)
                .then(|| std::fs::read(&p).ok())
                .flatten();
            #[cfg(target_family = "wasm")]
            let bytes = None;
            c.files.push(new_file(name, size, Source::Path(p), bytes));
        }
        cx.notify();
    }

    pub fn remove_new_file(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(c) = &mut self.create
            && at < c.files.len()
        {
            c.files.remove(at);
            cx.notify();
        }
    }
}
