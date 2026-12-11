//! Toast stack shown bottom-right.
//!
//! Owns: `Tracklet::render_toasts`.
//! Entry points: `toasts_view` (called from `root_view`).
//! Depends on: `app::Toast`, `ui::motion::glide` (reflow); toasts pushed with `push_undo_toast` get an Undo button while their
//! change is still the newest one (`actions/undo.rs`). A pointer on a toast holds every toast
//! (`app::ToastClock`); each new one is said aloud.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Hold the toasts while the pointer is on one, let them go when it leaves.
    pub(crate) fn hold_toasts(&mut self, held: bool, cx: &mut Context<Self>) {
        let now = web_time::Instant::now();
        if held {
            self.toast_clock.hold_at(now);
        } else {
            let live: Vec<_> = self.toasts.iter().map(|(_, at)| *at).collect();
            self.toast_clock.release_at(live, now);
        }
        cx.notify();
    }

    /// Toasts view.
    pub(crate) fn render_toasts(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let clock = &self.toast_clock;
        self.toasts
            .retain(|(_, at)| clock.age(*at) < ui::motion::TOAST_TTL);
        if self.toasts.is_empty() {
            self.undo_toasts.clear();
            self.toast_clock.clear();
            return None;
        }
        for (message, at) in &self.toasts {
            if self.toast_clock.first_time(*at) {
                ui::announce(message);
            }
        }
        let cards: Vec<AnyElement> = self
            .toasts
            .iter()
            .map(|(message, at)| {
                let at = *at;
                let undo = self.toast_undo_available(at).then(|| {
                    let this = cx.entity();
                    ToastAction::new(i18n::t(i18n::MAC_PAGES_UNDO), move |_, _, cx| {
                        this.update(cx, |t, cx| t.undo_from_toast(at, cx))
                    })
                });
                // Stable while older toasts disappear.
                let key = at.duration_since(self.started).as_nanos() as usize;
                let (age, since) = (self.toast_clock.age(at), self.toast_clock.since(at));
                let card = ui::toast_card(key, message.clone(), undo, age, since, cx);
                let held = div()
                    .id(("toast-hold", key))
                    .flex()
                    .on_hover(cx.listener(|this, over: &bool, _, cx| this.hold_toasts(*over, cx)))
                    .child(card);
                // Older toasts slide up (or down) when the stack changes.
                ui::motion::glide(("toast", key), held).into_any_element()
            })
            .collect();
        Some(
            div()
                .absolute()
                .bottom(px(18.))
                .left_0()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .children(cards)
                .into_any_element(),
        )
    }
}
