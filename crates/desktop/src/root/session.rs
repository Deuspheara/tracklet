//! The saved session's profile, local data paths, the connect flow and the cold-start UI snapshot.
//!
//! Owns: `UiSnapshot`, `Link`, `Root::connect`, the apply pump.
//! Entry points: `Root::connect`, `session_store`, `data_path`, `Tracklet::snapshot`.
//! Depends on: `services::session_store` (where the session is kept). Not allowed: rendering.
use super::auth::Step;
use super::offline::{self, Me};
use super::{Root, stage::Stage};
use crate::app::Tracklet;
use crate::i18n;
use crate::services::session_store::{Saved, SessionStore};
use gpui::{AppContext as _, Context, Entity, WeakEntity, Window};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use sync_client::Conn;
use sync_client::runtime::{RuntimeConfig, SyncHandle};
use uuid::Uuid;

/// `connect` outcome for an account that has no workspace yet: start onboarding instead.
pub(super) const NO_WORKSPACE: &str = "\u{0}no-workspace";

/// `connect` outcome for a session the server no longer accepts.
pub(super) const SESSION_EXPIRED: &str = "Your session has expired. Sign in again.";

/// A workspace connection opened by this run. Kept for the app's lifetime (the store owns the
/// persistence thread) and shut down by signing out.
pub(super) struct Link {
    pub(super) sync: SyncHandle,
    pub(super) store: crate::platform::Store,
    pub(super) path: std::path::PathBuf,
    /// Opened from the local copy because the server did not answer.
    pub(super) offline: bool,
}

/// The last rendered screen, stored locally for an instant cold start.
#[derive(Serialize, Deserialize, Default)]
pub struct UiSnapshot {
    pub title: String,
    pub rows: Vec<(String, String, i64, String, i64)>, // identifier, title, state kind, state color, priority
}

/// `TRACKLET_PROFILE` separates sessions and local databases (run two users side by side).
fn profile() -> String {
    std::env::var("TRACKLET_PROFILE").unwrap_or_else(|_| "default".into())
}
/// Where this profile's session is kept.
pub(super) fn session_store() -> Option<SessionStore> {
    SessionStore::open(&profile())
}
/// The directory of this profile's local databases.
pub(super) fn data_dir() -> Option<std::path::PathBuf> {
    crate::services::paths::data_root().map(|d| d.join(profile()))
}
pub(super) fn data_path(account: Uuid, ws: Uuid) -> Option<std::path::PathBuf> {
    let d = data_dir()?;
    crate::platform::fs::create_dir_all(&d).ok()?;
    Some(d.join(format!("{account}-{ws}.sqlite")))
}

type Connected = Result<(Link, Uuid), String>;

/// `(account, workspace)` to open from the server's `/me`: the workspace `wanted`, else the one
/// `TRACKLET_WORKSPACE` names, else the first.
fn chosen_workspace(me: &serde_json::Value, wanted: Option<Uuid>) -> Result<(Uuid, Uuid), String> {
    if me["workspaces"].as_array().is_none_or(|a| a.is_empty()) {
        // First sign-in of a new account: onboarding creates its workspace.
        return Err(NO_WORKSPACE.to_string());
    }
    let account: Uuid = me["id"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or(i18n::t(i18n::MAC_ONBOARDING_THE_SERVER_DID_NOT_ANSWER_AS))?;
    let slug = std::env::var("TRACKLET_WORKSPACE").ok();
    let ws = me["workspaces"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|w| {
                    wanted.is_some_and(|x| w["id"].as_str() == Some(&x.to_string()))
                        || slug
                            .as_deref()
                            .is_some_and(|s| w["slug"].as_str() == Some(s))
                })
                .or(a.first())
        })
        .ok_or(NO_WORKSPACE)?;
    let workspace = ws["id"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or("bad workspace id")?;
    Ok((account, workspace))
}

impl Root {
    pub(super) fn connect(
        &mut self,
        token: String,
        workspace: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Onboarding calls (join, create) use it, also after a restored session.
        self.token = Some(token.clone());
        let server = self.server.clone();
        let rt = self.rt.clone();
        let (tx, rx) = futures::channel::oneshot::channel::<Connected>();
        rt.spawn(async move {
            let res: Connected = async {
                let local = offline::local_copy(&server, &token, workspace);
                let wait = if local.is_some() {
                    offline::QUICK
                } else {
                    offline::PATIENT
                };
                let (account, ws_id, offline) = match offline::ask_me(&server, &token, wait).await {
                    Me::Expired => return Err(SESSION_EXPIRED.to_string()),
                    Me::Unreachable(why) => {
                        let (account, ws_id) = local.ok_or(why)?;
                        (account, ws_id, true)
                    }
                    Me::Answer(me) => {
                        let (account, ws_id) = chosen_workspace(&me, workspace)?;
                        (account, ws_id, false)
                    }
                };
                if let Some(sessions) = session_store() {
                    let saved = Saved {
                        server: server.clone(),
                        token: token.clone(),
                        account_id: account,
                        workspace_id: ws_id,
                    };
                    if let Err(e) = sessions.save(&saved) {
                        tracing::warn!(error = %e, "could not save the session");
                    }
                }
                let path = data_path(account, ws_id).ok_or("no data directory")?;
                let store = crate::platform::open_store(&path, ws_id).await?;
                let cfg = RuntimeConfig {
                    base_url: server,
                    token,
                    workspace_id: ws_id,
                    user_id: account,
                    client_id: Uuid::now_v7(),
                    immediate: false,
                    codec: protocol::Codec::default(),
                };
                let sync = SyncHandle::start(cfg, Some(Box::new(store.handle()))).await;
                let link = Link {
                    sync,
                    store,
                    path,
                    offline,
                };
                Ok((link, account))
            }
            .await;
            let _ = tx.send(res);
        });
        let started = self.started;
        cx.spawn_in(window, async move |this, cx| {
            let res = rx.await.unwrap_or_else(|_| Err("startup cancelled".into()));
            let _ = this.update_in(cx, |t, window, cx| match res {
                Ok((link, account)) => {
                    let (sync, handle) = (link.sync.clone(), link.store.handle());
                    let offline = link.offline;
                    let app = cx.new(|cx| {
                        Tracklet::new(sync.clone(), handle.clone(), account, started, window, cx)
                    });
                    // Restore sidebar, last route, scroll and favourites before the first paint.
                    let saved = crate::services::window_state::load();
                    app.update(cx, |a, cx| {
                        a.nav.persist = true;
                        a.restore_window_state(&saved, window, cx);
                        a.refresh_workspaces(cx);
                    });
                    t._subs.push(cx.subscribe_in(
                        &app,
                        window,
                        |this: &mut Root, _a, ev: &crate::app::AppEvent, window, cx| {
                            this.on_app_event(ev.clone(), window, cx)
                        },
                    ));
                    t.stage = Stage::Ready(app.clone());
                    t.parked = None;
                    t.links.push(link);
                    start_pump(&app, sync, handle, offline, window, cx);
                    app.read(cx).focus.clone().focus(window, cx);
                    // A link or notification click that arrived while starting up.
                    t.deliver_open_requests(window, cx);
                    cx.notify();
                }
                Err(e) if e == NO_WORKSPACE => {
                    t.stage = Stage::Login;
                    t.auth.update(cx, |a, cx| a.start_join(window, cx));
                    t.deliver_open_requests(window, cx);
                    cx.notify();
                }
                Err(e) => {
                    t.stage = Stage::Login;
                    t.token = None;
                    let expired = e == SESSION_EXPIRED;
                    if expired && let Some(sessions) = session_store() {
                        sessions.clear();
                    }
                    let e = if expired {
                        crate::i18n::t(crate::i18n::AUTH_BANNER_SESSION_EXPIRED).to_string()
                    } else {
                        e
                    };
                    t.auth.update(cx, |a, cx| {
                        a.goto(Step::Landing, window, cx);
                        a.fail(e, cx);
                    });
                    t.deliver_open_requests(window, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// One apply per frame: IO threads queue decoded messages; this task applies them in batches.
fn start_pump(
    app: &Entity<Tracklet>,
    sync: SyncHandle,
    store: crate::platform::StoreHandle,
    offline: bool,
    window: &mut Window,
    cx: &mut Context<Root>,
) {
    use futures::StreamExt;
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
    sync.set_on_change(move || {
        let _ = tx.unbounded_send(());
    });
    // Flush the window state when the app quits (Cmd-Q, last window closed).
    let quit = app.downgrade();
    cx.on_app_quit(move |_, cx| {
        let _ = quit.update(cx, |t, _| t.flush_window_state());
        std::future::ready(())
    })
    .detach();
    let weak = app.downgrade();
    cx.spawn_in(window, async move |_this, cx| {
        while rx.next().await.is_some() {
            while rx.try_recv().is_ok() {}
            if weak.update(cx, |t, cx| t.on_data(cx)).is_err() {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(4))
                .await;
        }
    })
    .detach();
    // Status line, toast expiry, and the UI snapshot for the next cold start.
    let weak = app.downgrade();
    let root: WeakEntity<Root> = cx.weak_entity();
    cx.spawn_in(window, async move |_this, cx| {
        let mut n = 0u64;
        // An offline start could not list the workspaces: ask once the connection is live.
        let mut unlisted = offline;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            n += 1;
            let alive = weak.update_in(cx, |t, window, cx| {
                t.status = t.sync.status();
                if unlisted && t.status.conn == Some(Conn::Live) {
                    unlisted = false;
                    t.refresh_workspaces(cx);
                }
                if refused(&t.status) {
                    // The session may have been ended elsewhere: the root asks the server.
                    let root = root.clone();
                    window.defer(cx, move |window, cx| {
                        let _ = root.update(cx, |r, cx| r.check_session(window, cx));
                    });
                }
                t.shell_tick(window);
                t.drive_open_requests(web_time::Instant::now(), window, cx);
                if n.is_multiple_of(4) {
                    let snap = t.snapshot();
                    store_save(&store, snap);
                }
                cx.notify();
            });
            if alive.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// The server closed the connection because it no longer accepts the credentials.
fn refused(status: &sync_client::runtime::Status) -> bool {
    status
        .last_error
        .as_deref()
        .is_some_and(|e| e.contains("Unauthorized"))
}

fn store_save(store: &crate::platform::StoreHandle, snap: UiSnapshot) {
    if let Ok(b) = serde_json::to_vec(&snap) {
        store.save_ui_snapshot(b);
    }
}

impl Root {
    /// Requests from the running app: switch workspace, create a workspace.
    pub(super) fn on_app_event(
        &mut self,
        ev: crate::app::AppEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(ev, crate::app::AppEvent::SignOut) {
            return self.sign_out(window, cx);
        }
        let Some(saved) = session_store().and_then(|s| s.load()) else {
            return;
        };
        match ev {
            crate::app::AppEvent::SignOut => {}
            crate::app::AppEvent::SwitchWorkspace(id) => {
                self.snapshot = None;
                self.stage = Stage::Connecting;
                self.connect(saved.token, Some(id), window, cx);
            }
            crate::app::AppEvent::NewWorkspace => {
                self.start_new_workspace(saved.token, window, cx);
            }
        }
        cx.notify();
    }
}

impl Tracklet {
    /// The screen as last rendered, for an instant cold start.
    pub fn snapshot(&self) -> UiSnapshot {
        let rows = self.sync.read(|c| {
            self.items
                .iter()
                .filter_map(|it| {
                    if let crate::data::Item::Issue(id) = it {
                        Some(*id)
                    } else {
                        None
                    }
                })
                .take(40)
                .filter_map(|id| {
                    let r = c.pool.get(model::ModelKind::Issue, id)?;
                    let st = r
                        .id_field("state_id")
                        .and_then(|s| self.lookup.states.get(&s));
                    Some((
                        self.lookup.identifier(r),
                        r.str("title").to_string(),
                        st.map_or(1, |s| s.kind),
                        "#8d969a".to_string(),
                        r.int("priority"),
                    ))
                })
                .collect()
        });
        UiSnapshot {
            title: self.view_title_pub(),
            rows,
        }
    }
}
