//! Undo and redo of local mutations, and the toasts that offer them.
//! Owns: `impl Tracklet` methods for this concern. Entry points: undo, redo, push_undo_toast,
//! toast_undo_available, undo_from_toast.
//! Invariant: a toast's Undo button only ever reverts the change that toast announced.
use crate::app::Tracklet;
use crate::i18n;
use gpui::Context;
use sync_client::ClientCore;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.history_step(ClientCore::undo, i18n::t(i18n::MAC_APP_NOTHING_TO_UNDO), cx);
    }
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.history_step(ClientCore::redo, i18n::t(i18n::MAC_APP_NOTHING_TO_REDO), cx);
    }

    fn history_step(
        &mut self,
        step: fn(&mut ClientCore, i64) -> Option<Uuid>,
        empty: &'static str,
        cx: &mut Context<Self>,
    ) {
        // The core explains a refused step itself (an event that becomes a toast).
        let (done, explained) = self.sync.with_core(|c| {
            let done = step(c, now_ms());
            (done, !c.events.is_empty())
        });
        if done.is_none() && !explained {
            self.toasts.push((empty.into(), Instant::now()));
        }
        // Triage overlays of the inbox would hide a restored row: the pool is the truth again.
        if done.is_some() {
            self.forget_inbox_overlays();
        }
        self.after_local(cx);
    }

    /// Show `message` with an Undo button bound to transaction `tx`.
    pub fn push_undo_toast(&mut self, message: String, tx: Uuid) {
        let at = Instant::now();
        self.toasts.push((message, at));
        self.undo_toasts
            .retain(|(t, _)| self.toast_clock.age(*t) < ui::motion::TOAST_TTL);
        self.undo_toasts.push((at, tx));
    }

    /// Whether the toast pushed at `at` can still undo its own change (nothing newer on top).
    pub fn toast_undo_available(&self, at: Instant) -> bool {
        let Some((_, tx)) = self.undo_toasts.iter().find(|(t, _)| *t == at) else {
            return false;
        };
        self.sync.read(|c| c.undo_head() == Some(*tx))
    }

    /// The Undo button of the toast pushed at `at`.
    pub fn undo_from_toast(&mut self, at: Instant, cx: &mut Context<Self>) {
        if !self.toast_undo_available(at) {
            return;
        }
        self.toasts.retain(|(_, t)| *t != at);
        self.undo_toasts.retain(|(t, _)| *t != at);
        // The toast under the pointer is gone: nothing will say the pointer left it.
        self.hold_toasts(false, cx);
        self.undo(cx);
    }
}
