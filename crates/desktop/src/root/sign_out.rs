//! Ending the session: connections closed, the server told, the saved session forgotten and the
//! local copies of the account removed (a database that still holds unsent changes is kept),
//! with the downloaded attachments and agent prompts in the cache folder and what was typed into
//! search and filters. A session the server
//! ended erases nothing.
//! Also asks the server whether a refused session is still alive.
//!
//! Owns: `Root::{sign_out, check_session}`, `remove_local_data`, `remove_cached_copies`.
//! Entry points: `Root::on_auth`, `Root::on_app_event`, the status tick of `session`.
//! Depends on: `session` (saved session, local data paths).
use super::session::{data_dir, session_store};
use super::{Root, stage::Stage};
use crate::i18n::{self, t};
use gpui::{Context, Window};
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;
use web_time::Instant;

/// Least time between two questions about a refused session.
const CHECK_EVERY: Duration = Duration::from_secs(60);

impl Root {
    /// "Log out": works offline too (the server session then expires on its own).
    pub(super) fn sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = session_store().and_then(|s| s.load());
        let token = self
            .token
            .take()
            .or_else(|| saved.as_ref().map(|s| s.token.clone()));
        // Close every connection; databases with unsent changes stay open until they are written.
        let mut unsent = Vec::new();
        for link in self.links.drain(..) {
            link.sync.pump();
            let pending = link.sync.status().pending > 0;
            link.sync.shutdown();
            if pending {
                unsent.push(link.path);
                // Its thread finishes writing the outbox.
                std::mem::forget(link.store);
            } else {
                link.store.close();
            }
        }
        if let Some(token) = token {
            // Best effort: nothing waits for the answer.
            let told = self.post_as("/auth/sign-out", serde_json::json!({}), Some(token));
            cx.background_executor()
                .spawn(async move {
                    let _ = told.await;
                })
                .detach();
        }
        if let Some(sessions) = session_store() {
            sessions.clear();
        }
        let kept = match (&saved, data_dir()) {
            (Some(s), Some(dir)) => remove_local_data(&dir, s.account_id, &unsent),
            _ => unsent.len(),
        };
        {
            use crate::services::window_state as ws;
            if let (Some(recent), Some(window)) = (ws::recent_searches_path(), ws::path()) {
                ws::forget_typed_text(&recent, &window);
            }
        }
        // A browser has no cache folder.
        #[cfg(not(target_family = "wasm"))]
        if let Some(cache) = crate::services::paths::cache_root() {
            remove_cached_copies(&cache);
        }
        let message = if kept == 0 {
            i18n::AUTH_BANNER_LOGGED_OUT
        } else {
            i18n::AUTH_BANNER_LOGGED_OUT_UNSENT
        };
        self.show_sign_in(t(message), window, cx);
    }

    /// Back to the first sign-in screen with `banner`.
    fn show_sign_in(&mut self, banner: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Login;
        self.token = None;
        self.parked = None;
        self.snapshot = None;
        self.new_workspace = None;
        self.opens.clear();
        let banner = banner.to_string();
        self.auth
            .update(cx, |a, cx| a.signed_out(banner, window, cx));
        cx.notify();
    }

    /// The sync connection was refused: if the server no longer knows the session (signed out
    /// elsewhere, expired), forget it and show sign-in. Local data stays.
    pub(super) fn check_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.stage, Stage::Ready(_))
            || self
                .session_checked
                .is_some_and(|at| at.elapsed() < CHECK_EVERY)
        {
            return;
        }
        let Some(token) = self.token.clone() else {
            return;
        };
        self.session_checked = Some(Instant::now());
        let url = format!("{}/me", self.server);
        let asked = self.rt.spawn(async move {
            reqwest::Client::new()
                .get(url)
                .bearer_auth(token)
                .timeout(Duration::from_secs(15))
                .send()
                .await
                .map(|r| r.status() == reqwest::StatusCode::UNAUTHORIZED)
                .unwrap_or(false)
        });
        cx.spawn_in(window, async move |this, cx| {
            if !asked.await.unwrap_or(false) {
                return;
            }
            let _ = this.update_in(cx, |t, window, cx| {
                for link in t.links.drain(..) {
                    link.sync.pump();
                    link.sync.shutdown();
                    std::mem::forget(link.store);
                }
                if let Some(sessions) = session_store() {
                    sessions.clear();
                }
                t.show_sign_in(i18n::t(i18n::AUTH_BANNER_SESSION_EXPIRED), window, cx);
            });
        })
        .detach();
    }
}

/// Delete what was copied out of the account into the cache folder `cache`: downloaded
/// attachments and the prompts (issue text and comments) written for agents. Crash reports and
/// anything else there stay.
#[cfg(not(target_family = "wasm"))]
fn remove_cached_copies(cache: &Path) {
    for folder in ["attachments", "agent"] {
        // A link met on the way is removed itself, never what it points to.
        let _ = crate::platform::fs::remove_dir_all(cache.join(folder));
    }
}

/// The workspace of a local database named `<account>-<workspace>.sqlite`.
fn workspace_of(file: &str, account: Uuid) -> Option<Uuid> {
    file.strip_prefix(&format!("{account}-"))?
        .strip_suffix(".sqlite")?
        .parse()
        .ok()
}

/// Delete `account`'s local databases in `dir`, keeping those with unsent changes (`unsent`
/// names the ones already known to have some). Returns how many were kept.
fn remove_local_data(dir: &Path, account: Uuid, unsent: &[PathBuf]) -> usize {
    let Ok(entries) = crate::platform::fs::list(dir) else {
        return 0;
    };
    let mut kept = 0;
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let Some(workspace) = workspace_of(name, account) else {
            continue;
        };
        if unsent.contains(&path) {
            kept += 1;
            continue;
        }
        if !remove_database(path, workspace) {
            kept += 1;
        }
    }
    kept
}

/// Delete the database at `path` unless it holds unsent changes; whether it was deleted.
#[cfg(not(target_family = "wasm"))]
fn remove_database(path: PathBuf, workspace: Uuid) -> bool {
    if holds_unsent_changes(&path, workspace) {
        return false;
    }
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.clone().into_os_string();
        file.push(suffix);
        let _ = crate::platform::fs::remove_file(PathBuf::from(file));
    }
    true
}

/// IndexedDB answers later, so the check and the deletion run on their own; only the databases
/// already known to hold unsent changes are counted as kept.
#[cfg(target_family = "wasm")]
fn remove_database(path: PathBuf, _workspace: Uuid) -> bool {
    wasm_bindgen_futures::spawn_local(async move {
        let name = path.display().to_string();
        if !store_web::has_unsent(&name).await && store_web::delete_database(&name).await.is_ok() {
            let _ = crate::platform::fs::remove_file(&path);
        }
    });
    true
}

/// A database that cannot be read counts as holding changes: never destroy what is unknown.
#[cfg(not(target_family = "wasm"))]
fn holds_unsent_changes(path: &Path, workspace: Uuid) -> bool {
    use sync_client::LocalStore;
    let Ok(mut store) = crate::platform::Store::open(path, workspace) else {
        return true;
    };
    let unsent = match store.load() {
        Ok(state) => state.is_some_and(|s| !s.outbox.is_empty() || s.held > 0),
        Err(_) => true,
    };
    store.close();
    unsent
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::*;
    use protocol::{Op, Transaction};
    use store_sqlite::SqliteStore;
    use sync_client::{LocalStore, PersistBatch};

    fn database(dir: &Path, account: Uuid, ws: Uuid, unsent: bool) -> PathBuf {
        let path = dir.join(format!("{account}-{ws}.sqlite"));
        let mut store = SqliteStore::open(&path, ws).unwrap();
        let mut batch = PersistBatch {
            cursor: Some(1),
            ..Default::default()
        };
        if unsent {
            let tx = Transaction {
                tx_id: Uuid::now_v7(),
                ops: vec![Op::Delete {
                    model: ModelKind::Issue,
                    id: Uuid::now_v7(),
                }],
                client_ts: 1,
            };
            batch.outbox_put.push(tx);
        }
        store.apply(batch).unwrap();
        store.close();
        path
    }

    #[test]
    fn only_this_accounts_fully_synced_databases_are_removed() {
        let dir = std::env::temp_dir().join(format!("tracklet-signout-{}", std::process::id()));
        let _ = crate::platform::fs::remove_dir_all(&dir);
        crate::platform::fs::create_dir_all(&dir).unwrap();
        let (me, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let synced = database(&dir, me, Uuid::from_u128(10), false);
        let unsent = database(&dir, me, Uuid::from_u128(11), true);
        let known_unsent = database(&dir, me, Uuid::from_u128(12), false);
        let theirs = database(&dir, other, Uuid::from_u128(10), false);
        crate::platform::fs::write(dir.join("notes.txt"), "x").unwrap();
        assert_eq!(
            remove_local_data(&dir, me, std::slice::from_ref(&known_unsent)),
            2
        );
        assert!(!synced.exists());
        assert!(unsent.exists() && known_unsent.exists() && theirs.exists());
        assert!(dir.join("notes.txt").exists());
        let _ = crate::platform::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_the_copies_of_attachments_and_prompts_leave_the_cache() {
        let dir = std::env::temp_dir().join(format!("tracklet-cache-{}", Uuid::now_v7()));
        let cache = dir.join("cache");
        let outside = dir.join("outside");
        let write = |file: PathBuf| {
            crate::platform::fs::create_dir_all(file.parent().unwrap()).unwrap();
            crate::platform::fs::write(&file, "x").unwrap();
            file
        };
        let gone = [
            write(cache.join("attachments/a1")),
            write(cache.join("attachments/open/a1/notes.pdf")),
            write(cache.join("agent/i1/prompt.md")),
            write(cache.join("agent/i1/files/0-trace.png")),
        ];
        let kept = [
            write(cache.join("crashes/report.dmp")),
            write(outside.join("mine.txt")),
        ];
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, cache.join("attachments/link")).unwrap();
        remove_cached_copies(&cache);
        assert!(gone.iter().all(|f| !f.exists()));
        assert!(kept.iter().all(|f| f.exists()));
        // Nothing to remove is not an error.
        remove_cached_copies(&cache);
        let _ = crate::platform::fs::remove_dir_all(dir);
    }
}
