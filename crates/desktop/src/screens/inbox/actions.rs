//! Inbox mutations: select, move, archive, delete, snooze, mark read, undo.
//! Owns: `select_notification`, `move_notification_selection`, `dismiss_notification`, `archive_notification`, `delete_notification`, `inbox_snooze_until`, `toggle_notification_unread`, undo and bulk read actions.
//! Snooze / archive persist through `persist.rs`; every write goes through `Tracklet::mutate`.
use super::*;
use crate::i18n;
use sync_client::Change;

impl Tracklet {
    /// Select a notification, mark it read and show its issue.
    pub(crate) fn select_notification(&mut self, nid: Uuid, cx: &mut Context<Self>) {
        self.inbox_ui.sel = Some(nid);
        self.inbox_ui.menu = None;
        self.mark_read(nid, cx);
        self.rebuild_inbox();
        if let Some(i) = self.inbox_pos() {
            self.cursor = i;
            self.inbox_ui.scroll.scroll_to_item(i);
        }
        if let Some(i) = self.inbox_issue_of(nid) {
            self.sync.want(ModelKind::Comment, "issue_id", i);
            self.sync.want(ModelKind::IssueHistory, "issue_id", i);
            self.sync.want(ModelKind::Reaction, "issue_id", i);
            self.sync.want(ModelKind::GitLink, "issue_id", i);
            self.sync.want(ModelKind::ExternalLink, "issue_id", i);
            self.sync.want(ModelKind::IssueWorkspace, "issue_id", i);
            self.sync
                .want(ModelKind::IssueDescriptionVersion, "issue_id", i);
        }
        self.inbox_ui
            .preview_scroll
            .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        // A comment or mention notification shows its comment, not the top of the issue.
        if let Some(i) = self.inbox_issue_of(nid) {
            self.reveal_notified(nid, i, cx);
        }
        cx.notify();
    }

    /// J/K and arrows: move the selection; the preview follows.
    pub(crate) fn move_notification_selection(&mut self, d: isize, cx: &mut Context<Self>) {
        if self.inbox.is_empty() {
            return;
        }
        let next = match self.inbox_pos() {
            Some(p) => (p as isize + d).clamp(0, self.inbox.len() as isize - 1) as usize,
            None => 0,
        };
        let nid = self.inbox[next];
        self.select_notification(nid, cx);
    }

    /// Snapshot the rows of `ids` before they leave the list, so they can fade and collapse.
    fn begin_inbox_exit(&mut self, ids: &[Uuid], cx: &mut Context<Self>) {
        if !self.exits.animates() || ids.is_empty() || ids.len() > EXIT_CAP {
            return;
        }
        let generation = self.exits.next_generation();
        let new: Vec<LeavingNotification> = self
            .inbox
            .iter()
            .enumerate()
            .filter(|(_, n)| ids.contains(n))
            .filter_map(|(at, n)| {
                Some(LeavingNotification {
                    at,
                    generation,
                    row: self.nrow(*n)?,
                })
            })
            .collect();
        if new.is_empty() {
            return;
        }
        self.inbox_ui.leaving.retain(|l| !ids.contains(&l.row.id));
        self.inbox_ui.leaving.extend(new);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(exit_hold()).await;
            this.update(cx, |t, cx| {
                t.inbox_ui.leaving.retain(|l| l.generation != generation);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Notifications archived from another device fade like local ones (a local archive is
    /// already in `InboxUi::archived`, so it is not counted twice). Call before the rebuild.
    pub(crate) fn begin_remote_inbox_exits(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        if !matches!(self.view, View::Inbox) {
            return;
        }
        let archived: Vec<Uuid> = self.sync.read(|c| {
            changes
                .iter()
                .filter(|ch| ch.model == ModelKind::NotificationState)
                .filter_map(|ch| c.pool.get(ModelKind::NotificationState, ch.id))
                .filter(|s| s.get("archived_at").is_some_and(|v| !v.is_null()))
                .filter_map(|s| s.id_field("notification_id"))
                .filter(|n| {
                    !self.inbox_ui.archived.contains(n)
                        && !self.inbox_ui.leaving.iter().any(|l| l.row.id == *n)
                })
                .collect()
        });
        self.begin_inbox_exit(&archived, cx);
    }

    /// A notification that is news again (more reactions) and that the server took out of the
    /// archive must not stay hidden by the overlay of an earlier archive on this device.
    pub(crate) fn resurface_notifications(&mut self, changes: &[Change]) {
        if self.inbox_ui.archived.is_empty() {
            return;
        }
        let back: Vec<Uuid> = self.sync.read(|c| {
            changes
                .iter()
                .filter(|ch| ch.model == ModelKind::Notification)
                .filter_map(|ch| c.pool.get(ModelKind::Notification, ch.id))
                .filter(|n| {
                    n.int("kind") == KIND_REACTION
                        && n.get("read_at").is_some_and(Value::is_null)
                        && c.pool
                            .get(
                                ModelKind::NotificationState,
                                model::notification_state_id(n.id),
                            )
                            .is_none_or(|s| s.get("archived_at").is_none_or(Value::is_null))
                })
                .map(|n| n.id)
                .collect()
        });
        for n in back {
            self.inbox_ui.archived.remove(&n);
        }
    }

    /// Drop the local snooze / archive overlays: after an undo or redo the stored rows decide.
    pub(crate) fn forget_inbox_overlays(&mut self) {
        self.inbox_ui.archived.clear();
        self.inbox_ui.snoozed.clear();
        self.inbox_ui.undo = None;
    }

    /// `pos` is where the notification was before it left the list.
    fn dismiss_notification(
        &mut self,
        nid: Uuid,
        pos: Option<usize>,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        self.inbox_ui.undo = Some(InboxUndo {
            text: text.into(),
            id: nid,
            at: Instant::now(),
        });
        self.inbox_ui.menu = None;
        if self.inbox_ui.sel == Some(nid) {
            self.inbox_ui.sel = None;
        }
        self.rebuild_inbox();
        // The cursor advances to the next row (or the previous one at the end).
        if pos.is_some() && !self.inbox.is_empty() {
            let i = pos.unwrap_or(0).min(self.inbox.len() - 1);
            let n = self.inbox[i];
            self.select_notification(n, cx);
        }
        // The toast expires on its own.
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
        cx.notify();
    }

    /// `E`: archive (mark done) the selected notification, with an Undo toast.
    pub(crate) fn archive_notification(&mut self, cx: &mut Context<Self>) {
        if let Some(n) = self.inbox_ui.sel {
            let pos = self.inbox_pos();
            self.begin_inbox_exit(&[n], cx);
            self.inbox_ui.archived.insert(n);
            self.persist_notification_state(&[n], None, Some(Some(display_now_ms())), cx);
            self.dismiss_notification(n, pos, i18n::t(i18n::MAC_LISTS_NOTIFICATION_ARCHIVED), cx);
        }
    }

    /// Delete the selected notification (archived for good: the server owns the row).
    pub(crate) fn delete_notification(&mut self, cx: &mut Context<Self>) {
        if let Some(n) = self.inbox_ui.sel {
            let pos = self.inbox_pos();
            self.begin_inbox_exit(&[n], cx);
            self.inbox_ui.archived.insert(n);
            self.persist_notification_state(&[n], None, Some(Some(display_now_ms())), cx);
            self.dismiss_notification(n, pos, i18n::t(i18n::MAC_LISTS_NOTIFICATION_DELETED), cx);
        }
    }

    /// Snooze the selected notification until the given time (ms).
    pub(crate) fn inbox_snooze_until(&mut self, ms: i64, cx: &mut Context<Self>) {
        if let Some(n) = self.inbox_ui.sel {
            let pos = self.inbox_pos();
            // Rows stay listed when snoozed notifications are shown.
            if !self.inbox_ui.show_snoozed {
                self.begin_inbox_exit(&[n], cx);
            }
            self.inbox_ui.snoozed.insert(n, ms);
            self.persist_notification_state(&[n], Some(Some(ms)), None, cx);
            self.dismiss_notification(n, pos, i18n::t(i18n::MAC_LISTS_NOTIFICATION_SNOOZED), cx);
        }
    }

    /// `Shift+U`: toggle read / unread.
    pub(crate) fn toggle_notification_unread(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.inbox_ui.sel else { return };
        let unread = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Notification, n)
                .is_some_and(|r| r.get("read_at").is_some_and(Value::is_null))
        });
        if unread {
            self.mark_read(n, cx);
        } else {
            let mut f = Fields::new();
            f.insert("read_at".into(), Value::Null);
            self.mutate(
                vec![Op::Update {
                    model: ModelKind::Notification,
                    id: n,
                    fields: f,
                }],
                cx,
            );
        }
        self.rebuild_inbox();
        cx.notify();
    }

    /// Toggle the snooze menu.
    pub(crate) fn inbox_toggle_snooze_menu(&mut self, cx: &mut Context<Self>) {
        if self.inbox_ui.sel.is_some() {
            self.inbox_ui.menu =
                (self.inbox_ui.menu != Some(InboxMenu::Snooze)).then_some(InboxMenu::Snooze);
            cx.notify();
        }
    }

    /// Restore the last dismissed notification.
    pub(super) fn undo_inbox_dismiss(&mut self, cx: &mut Context<Self>) {
        if let Some(u) = self.inbox_ui.undo.take() {
            self.inbox_ui.archived.remove(&u.id);
            self.inbox_ui.snoozed.remove(&u.id);
            self.persist_notification_state(&[u.id], Some(None), Some(None), cx);
            self.rebuild_inbox();
            cx.notify();
        }
    }

    /// Mark every visible notification read.
    pub(super) fn inbox_mark_all_read(&mut self, cx: &mut Context<Self>) {
        self.mark_all_notifications_read(cx);
        self.inbox_ui.menu = None;
        self.rebuild_inbox();
        cx.notify();
    }

    /// Archive every read notification.
    pub(super) fn inbox_clear_read(&mut self, cx: &mut Context<Self>) {
        let read: Vec<Uuid> = self
            .inbox
            .iter()
            .copied()
            .filter(|n| self.nrow(*n).is_some_and(|r| !r.unread))
            .collect();
        self.begin_inbox_exit(&read, cx);
        self.persist_notification_state(&read, None, Some(Some(display_now_ms())), cx);
        self.inbox_ui.archived.extend(read);
        self.inbox_ui.sel = None;
        self.inbox_ui.menu = None;
        self.rebuild_inbox();
        cx.notify();
    }

    /// Open one of the header menus.
    pub(super) fn inbox_open_menu(&mut self, m: InboxMenu, cx: &mut Context<Self>) {
        self.inbox_ui.menu = (self.inbox_ui.menu != Some(m)).then_some(m);
        cx.notify();
    }
}
