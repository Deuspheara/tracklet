//! Notification delivery: native banners (`Sink`, `Osascript`) and the `Tracklet` glue that feeds
//! sync changes through `decide` and posts the result.
//!
//! Owns: `Sink`, `Osascript`, `Channel`, `suppressed`, `Tracklet::notify_arrivals`,
//! `Tracklet::post_banner`.
//! Not allowed: policy decisions (see `decide`).
use super::decide::*;
use crate::i18n;
/// Delivery of native banners. Replaced by a recorder in tests.
pub trait Sink {
    fn post(&self, b: &Banner);
}

/// Native banner delivery through `osascript`.
pub struct Osascript;

/// How a banner reaches the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// `UNUserNotificationCenter`: clickable. Only valid inside an app bundle.
    System,
    /// `osascript`: works for the plain binary, cannot call back.
    Script,
}

impl Channel {
    /// The channel of a process that is (not) running from an app bundle.
    pub fn for_bundle(bundled: bool) -> Channel {
        if bundled {
            Channel::System
        } else {
            Channel::Script
        }
    }
}

/// True when banners must never fire: capture / bench / tests / explicit opt-out.
pub fn suppressed() -> bool {
    cfg!(test)
        || std::env::var_os("TRACKLET_NO_NOTIFY").is_some()
        || std::env::args().any(|a| a == "--capture" || a == "--bench-scroll")
}

/// In a browser the page's own notifications stand in for `osascript`.
#[cfg(target_family = "wasm")]
impl Sink for Osascript {
    fn post(&self, b: &Banner) {
        crate::platform::notify(&b.title, &b.body);
    }
}

#[cfg(not(target_family = "wasm"))]
impl Sink for Osascript {
    fn post(&self, b: &Banner) {
        if !cfg!(target_os = "macos") || suppressed() {
            return;
        }
        let _ = std::process::Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "display notification (item 1 of argv) with title \"Tracklet\" subtitle (item 2 of argv)",
                "-e",
                "end run",
            ])
            .arg(&b.body)
            .arg(&b.title)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

use super::NotificationTarget;
use crate::app::Tracklet;
use crate::services::bundle;
use gpui::{Context, SystemNotification};
use model::ModelKind;
use sync_client::runtime::now_ms;
use sync_client::{Change, ChangeKind};

impl Tracklet {
    /// Called from `on_data` with the batch of pool changes.
    pub fn notify_arrivals(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        if suppressed() {
            return;
        }
        let me = self.me;
        let arrivals: Vec<Arrival> = self.sync.read(|c| {
            changes
                .iter()
                .filter(|ch| ch.model == ModelKind::Notification && ch.kind == ChangeKind::Added)
                .filter_map(|ch| {
                    let n = c.pool.get(ModelKind::Notification, ch.id)?;
                    if n.id_field("user_id") != Some(me) {
                        return None;
                    }
                    let issue = n
                        .id_field("issue_id")
                        .and_then(|i| c.pool.get(ModelKind::Issue, i));
                    let actor = self
                        .lookup
                        .user_name(n.id_field("actor_id").unwrap_or_default());
                    let kind = n.int("kind");
                    let title = issue
                        .map_or(i18n::t(i18n::MAC_SERVICES_AN_ISSUE).to_string(), |r| {
                            format!("{} {}", self.lookup.identifier(r), r.str("title"))
                        });
                    let body = match kind {
                        KIND_ASSIGNED => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_ASSIGNED_YOU), "actor", &actor)
                        }
                        KIND_MENTION => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_MENTIONED_YOU), "actor", &actor)
                        }
                        KIND_STATUS => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_STATUS_CHANGED_BY), "actor", &actor)
                        }
                        KIND_REACTION => crate::data::reaction_news(&c.pool, me, n).map_or(
                            i18n::fill(i18n::t(i18n::MAC_SERVICES_REACTED), "actor", &actor),
                            |news| news.headline(|u| self.lookup.user_name(u)),
                        ),
                        _ => i18n::fill(i18n::t(i18n::MAC_LISTS_COMMENTED), "actor", &actor),
                    };
                    Some(Arrival {
                        id: ch.id,
                        kind,
                        unread: n.get("read_at").is_some_and(model::Value::is_null),
                        created_at: n.int("created_at"),
                        issue: n.id_field("issue_id"),
                        title,
                        body,
                    })
                })
                .collect()
        });
        if arrivals.is_empty() {
            return;
        }
        let focused = crate::platform::focused(cx);
        let policy = Policy::from_prefs(&self.settings.prefs);
        let d = decide(&arrivals, &policy, now_ms(), focused, &self.notified);
        self.notified.extend(d.seen);
        if let Some(t) = d.toast {
            self.toasts.push((t, web_time::Instant::now()));
        }
        if let Some(b) = d.native {
            self.post_banner(&b, Channel::for_bundle(bundle::is_bundled()), cx);
        }
    }

    /// Show `b` on `channel`. The system channel asks the user for permission on first use.
    pub fn post_banner(&self, b: &Banner, channel: Channel, cx: &mut Context<Self>) {
        match channel {
            Channel::System => {
                let target = NotificationTarget {
                    workspace: self.workspace_id(),
                    notification: b.notification,
                    issue: b.issue,
                };
                cx.show_system_notification(SystemNotification {
                    tag: target.to_tag().into(),
                    title: b.title.clone().into(),
                    body: b.body.clone().into(),
                    actions: vec![],
                });
            }
            Channel::Script => Osascript.post(b),
        }
    }
}
