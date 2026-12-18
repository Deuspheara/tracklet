//! Upload flow: pick/drop/paste intake, presigned PUT with progress, retry, dismiss, delete.
//!
//! Owns: `put_bytes`, `do_upload`, `Tracklet::attach_paths|attach_pasted_image|pick_files|retry_upload|...`.
//! Not allowed: rendering or preview decoding.
use super::cache::{keep_image, ready};
use super::state::*;
use crate::api_client::{ApiClient, rt};
use crate::app::Tracklet;
use crate::i18n;
use futures::StreamExt as _;
use gpui::Context;
use model::*;
use protocol::Op;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;
use web_time::Instant;

/// The browser sends the body whole and reports how much of it has left.
#[cfg(target_family = "wasm")]
async fn put_bytes(
    url: &str,
    content_type: &str,
    data: Vec<u8>,
    tx: &futures::channel::mpsc::UnboundedSender<Ev>,
) -> Result<(), String> {
    let tx = tx.clone();
    let status = crate::platform::put_with_progress(url, content_type, &data, move |sent| {
        let _ = tx.unbounded_send(Ev::Progress(sent));
    })
    .await?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(i18n::fill(
            i18n::t(i18n::MAC_SERVICES_STORAGE_REJECTED),
            "status",
            status,
        ))
    }
}

#[cfg(not(target_family = "wasm"))]
async fn put_bytes(
    url: &str,
    content_type: &str,
    data: Vec<u8>,
    tx: &futures::channel::mpsc::UnboundedSender<Ev>,
) -> Result<(), String> {
    let total = data.len().max(1) as f32;
    let len = data.len();
    let tx2 = tx.clone();
    let mut sent = 0usize;
    let chunks: Vec<Vec<u8>> = data.chunks(64 * 1024).map(<[u8]>::to_vec).collect();
    let stream = futures::stream::iter(chunks).map(move |c| {
        sent += c.len();
        let _ = tx2.unbounded_send(Ev::Progress(sent as f32 / total));
        Ok::<Vec<u8>, std::convert::Infallible>(c)
    });
    let r = reqwest::Client::new()
        .put(url)
        .header("content-type", content_type)
        .header("content-length", len)
        .body(reqwest::Body::wrap_stream(stream))
        .timeout(std::time::Duration::from_secs(600))
        .send()
        .await
        .map_err(|e| format!("upload failed: {e}"))?;
    if r.status().is_success() {
        Ok(())
    } else {
        Err(i18n::fill(
            i18n::t(i18n::MAC_SERVICES_STORAGE_REJECTED),
            "status",
            r.status(),
        ))
    }
}

async fn do_upload(
    api: ApiClient,
    u: Upload,
    tx: futures::channel::mpsc::UnboundedSender<Ev>,
) -> Result<(String, Option<Uuid>), String> {
    let data = match &u.source {
        Source::Path(p) => crate::platform::async_fs::read(p)
            .await
            .map_err(|e| format!("cannot read file: {e}"))?,
        Source::Bytes(b) => b.as_ref().clone(),
    };
    let p = api
        .presign_upload(
            u.issue,
            u.name.clone(),
            data.len() as i64,
            u.content_type.clone(),
        )
        .await?;
    put_bytes(&p.url, &u.content_type, data, &tx).await?;
    Ok((p.s3_key, p.team_id))
}

impl Tracklet {
    // ------------------------------------------------------------------ intake
    /// Files from a drop, paste or the file dialog. Returns the pictures among those being
    /// uploaded, as `(attachment id, file name)`.
    pub fn attach_paths(
        &mut self,
        issue: Uuid,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Vec<(Uuid, String)> {
        let mut pictures = vec![];
        for p in paths {
            if p.is_dir() {
                self.toasts.push((
                    i18n::t(i18n::MAC_SERVICES_FOLDERS_CANNOT_BE_ATTACHED).into(),
                    Instant::now(),
                ));
                continue;
            }
            let name = p
                .file_name()
                .map_or("file".into(), |n| n.to_string_lossy().to_string());
            let size = std::fs::metadata(&p).map_or(0, |m| m.len() as usize);
            pictures.extend(self.begin_upload(issue, name, size, Source::Path(p), cx));
        }
        pictures
    }

    /// Attach what the new-issue modal holds to the issue it created.
    pub fn send_new_files(&mut self, issue: Uuid, files: Vec<NewFile>, cx: &mut Context<Self>) {
        for f in files {
            self.begin_upload(issue, f.name, f.size.max(0) as usize, f.source, cx);
        }
    }

    /// An image pasted from the clipboard.
    pub fn attach_pasted_image(
        &mut self,
        issue: Uuid,
        bytes: Vec<u8>,
        format: &str,
        cx: &mut Context<Self>,
    ) -> Option<(Uuid, String)> {
        let ext = if format == "jpeg" { "jpg" } else { format };
        let secs = now_secs() % 86_400;
        let name = format!(
            "Pasted image {:02}.{:02}.{:02}.{ext}",
            secs / 3600,
            secs / 60 % 60,
            secs % 60
        );
        let size = bytes.len();
        self.begin_upload(issue, name, size, Source::Bytes(Arc::new(bytes)), cx)
    }

    /// Files dropped on the page (the browser gives their bytes, not a place on a view): the CSV
    /// of an import waiting for its file, else attachments of the issue showing.
    #[cfg(target_family = "wasm")]
    pub fn files_dropped(
        &mut self,
        files: Vec<crate::platform::PickedFile>,
        cx: &mut Context<Self>,
    ) {
        let importing = self.overlay == crate::app::Overlay::Import
            && files
                .first()
                .is_some_and(|f| f.name.to_lowercase().ends_with(".csv"));
        if importing {
            if let Some(file) = files.into_iter().next() {
                self.import_picked(file, cx);
            }
            return;
        }
        let issue = self.detail.as_ref().map(|d| d.id).or_else(|| {
            (self.view == crate::data::View::Inbox)
                .then(|| self.inbox_ui.sel.and_then(|n| self.inbox_issue_of(n)))
                .flatten()
        });
        let Some(issue) = issue else {
            self.toasts.push((
                i18n::t(i18n::MAC_SERVICES_OPEN_AN_ISSUE_TO_ATTACH_FILES).into(),
                Instant::now(),
            ));
            cx.notify();
            return;
        };
        self.attach_picked(issue, files, cx);
    }

    #[cfg(target_family = "wasm")]
    fn attach_picked(
        &mut self,
        issue: Uuid,
        files: Vec<crate::platform::PickedFile>,
        cx: &mut Context<Self>,
    ) {
        for f in files {
            self.begin_upload(issue, f.name, f.size, Source::Bytes(Arc::new(f.bytes)), cx);
        }
    }

    /// The browser's file picker.
    #[cfg(target_family = "wasm")]
    pub fn pick_files(&mut self, issue: Uuid, cx: &mut Context<Self>) {
        let picked = crate::platform::pick_files("", true);
        cx.spawn(async move |this, cx| {
            let files = picked.await;
            let _ = this.update(cx, |t, cx| t.attach_picked(issue, files, cx));
        })
        .detach();
    }

    /// Native file picker (never used by captures).
    #[cfg(not(target_family = "wasm"))]
    pub fn pick_files(&mut self, issue: Uuid, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(i18n::t(i18n::MAC_SERVICES_ATTACH).into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |t, cx| {
                    t.attach_paths(issue, paths, cx);
                });
            }
        })
        .detach();
    }

    fn begin_upload(
        &mut self,
        issue: Uuid,
        name: String,
        size: usize,
        source: Source,
        cx: &mut Context<Self>,
    ) -> Option<(Uuid, String)> {
        let id = self.sync.with_core(|c| c.new_id());
        let ct = content_type_for(&name);
        let error = if size == 0 {
            Some(i18n::t(i18n::MAC_SERVICES_EMPTY_FILE).to_string())
        } else if size > MAX_BYTES {
            Some(i18n::fill(
                i18n::t(i18n::MAC_SERVICES_TOO_LARGE),
                "size",
                MAX_BYTES / 1024 / 1024,
            ))
        } else if ct.is_none() {
            Some(i18n::t(i18n::MAC_SERVICES_UNSUPPORTED_FILE_TYPE).to_string())
        } else {
            None
        };
        let failed = error.is_some();
        // The card shows the picture while the file is still on its way.
        if !failed && ct.is_some_and(ui::has_thumbnail) {
            let bytes = match &source {
                #[cfg(not(target_family = "wasm"))]
                Source::Path(p) => std::fs::read(p).ok(),
                #[cfg(target_family = "wasm")]
                Source::Path(_) => None,
                Source::Bytes(b) => Some(b.as_ref().clone()),
            };
            if let Some(bytes) = bytes {
                keep_image(id, ready(bytes), cx);
            }
        }
        // Pictures an editor can show in its text.
        let picture = (!failed
            && ct.is_some_and(|c| c.starts_with("image/") && !c.contains("heic")))
        .then(|| (id, name.clone()));
        global(cx).uploads.push(Upload {
            id,
            issue,
            name,
            content_type: ct.unwrap_or("application/octet-stream").into(),
            size: size as i64,
            progress: 0.,
            error,
            source,
        });
        if !failed {
            self.run_upload(id, cx);
        }
        cx.notify();
        picture
    }

    fn run_upload(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(u) = global(cx).uploads.iter_mut().find(|u| u.id == id) else {
            return;
        };
        u.error = None;
        u.progress = 0.;
        let u = u.clone();
        let api = ApiClient::from_sync(&self.sync);
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Ev>();
        let tx2 = tx.clone();
        cx.spawn(async move |this, cx| {
            // The server only takes a file for an issue it knows: a new one is sent first.
            while this
                .update(cx, |t, _| t.unsent_issue(u.issue))
                .is_ok_and(|unsent| unsent)
            {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
            }
            let wanted = this.update(cx, |_, cx| global(cx).uploads.iter().any(|x| x.id == id));
            if !wanted.is_ok_and(|w| w) {
                return;
            }
            rt().spawn(async move {
                let r = do_upload(api, u, tx2).await;
                let _ = tx.unbounded_send(Ev::Done(r));
            });
            while let Some(ev) = rx.next().await {
                let done = matches!(ev, Ev::Done(_));
                if this.update(cx, |t, cx| t.upload_event(id, ev, cx)).is_err() || done {
                    break;
                }
            }
        })
        .detach();
    }

    fn unsent_issue(&self, issue: Uuid) -> bool {
        self.sync.read(|c| {
            c.pending_txs().flat_map(|p| &p.tx.ops).any(
                |op| matches!(op, Op::Insert { model: ModelKind::Issue, id, .. } if *id == issue),
            )
        })
    }

    fn upload_event(&mut self, id: Uuid, ev: Ev, cx: &mut Context<Self>) {
        match ev {
            Ev::Progress(p) => {
                if let Some(u) = global(cx).uploads.iter_mut().find(|u| u.id == id) {
                    u.progress = p.min(1.);
                }
            }
            Ev::Done(Err(e)) => {
                let shown = self.detail.as_ref().map(|d| d.id);
                if let Some(u) = global(cx).uploads.iter_mut().find(|u| u.id == id) {
                    u.error = Some(e.clone());
                    if Some(u.issue) != shown {
                        let note = format!("{}: {e}", u.name);
                        self.toasts.push((note, Instant::now()));
                    }
                }
            }
            Ev::Done(Ok((key, team))) => {
                let g = global(cx);
                let Some(pos) = g.uploads.iter().position(|u| u.id == id) else {
                    return;
                };
                let u = g.uploads.remove(pos);
                let team = team.or_else(|| {
                    self.sync.read(|c| {
                        c.pool
                            .get(ModelKind::Issue, u.issue)
                            .and_then(|r| r.id_field("team_id"))
                    })
                });
                let Some(team) = team else { return };
                // Keep the bytes we already hold as the preview (no re-download).
                if let Source::Bytes(b) = &u.source {
                    keep_image(id, ready(b.as_ref().clone()), cx);
                }
                let row = Attachment {
                    id,
                    team_id: team,
                    issue_id: u.issue,
                    filename: u.name,
                    size: u.size,
                    content_type: u.content_type,
                    s3_key: key,
                    creator_id: self.me,
                    created_at: sync_client::runtime::now_ms(),
                };
                self.mutate(
                    vec![Op::Insert {
                        model: ModelKind::Attachment,
                        id,
                        fields: row.to_fields(),
                    }],
                    cx,
                );
            }
        }
        cx.notify();
    }

    /// Restart a failed upload.
    pub fn retry_upload(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.run_upload(id, cx);
        cx.notify();
    }

    /// Drop a pending or failed upload card.
    pub fn dismiss_upload(&mut self, id: Uuid, cx: &mut Context<Self>) {
        global(cx).uploads.retain(|u| u.id != id);
        cx.notify();
    }

    /// Delete a synced attachment row.
    pub fn remove_attachment(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.mutate(
            vec![Op::Delete {
                model: ModelKind::Attachment,
                id,
            }],
            cx,
        );
        global(cx).images.remove(&id);
    }
}
