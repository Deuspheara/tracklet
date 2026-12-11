//! Inbox: two panes (notification list + embedded issue preview).
//! Owns: `render_inbox`, empty pane, undo toast and the gpui actions of the screen.
//! Entry points: `Tracklet::render_inbox`.
//! Depends on: `state::InboxUi`; list, row, menus and preview live in sibling files.
//! Read state is `Notification.read_at`; snooze / archive persist in `NotificationState` rows (`persist.rs`),
//! with the local sets in `InboxUi` as the instant overlay. Delete archives (the server owns notifications).

mod actions;
mod document_preview;
mod filter;
mod list;
mod menus;
mod persist;
mod preview_actions;
mod preview_comment;
mod preview_pane;
mod priority;
mod row;
mod state;

use super::*;
use crate::i18n;
use crate::screens::shared::exit::{EXIT_CAP, exit_hold};
#[cfg(test)]
pub use filter::ActorPick;
pub use filter::{Actor, FilterDim, InboxFilters, IssueFacts};
use gpui::{ScrollHandle, actions};
use protocol::Op;
use row::ago_long;
pub use state::{InboxMenu, InboxUi, InboxUndo};
pub(crate) use state::{
    KIND_ASSIGNED, KIND_COMMENT, KIND_COMPLETED, KIND_DOCUMENT, KIND_MENTION, KIND_REACTION,
    KIND_REMINDER, KIND_STATUS,
};
use state::{LeavingNotification, NRow};
use std::collections::{HashMap, HashSet};
use web_time::Instant;

actions!(tracklet, [InboxSnooze, InboxToggleUnread, InboxDelete]);

const LIST_W: f32 = metrics::INBOX_COL_W;

/// Height of one notification row.
const ROW_H: f32 = 57.;

impl Tracklet {
    // ------------------------------------------------------------------ view
    /// Inbox screen: list pane plus preview pane.
    pub(crate) fn render_inbox(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let list = self.render_inbox_list(cx);
        let sel = self.inbox_ui.sel;
        let right = match sel.and_then(|n| self.inbox_issue_of(n)) {
            Some(i) => self.render_inbox_preview(i, cx),
            None => match sel.and_then(|n| self.inbox_document_of(n)) {
                Some(d) => self.render_inbox_document(d, cx),
                None => self.render_inbox_empty(cx),
            },
        };
        // Moving between notifications cross-fades the preview; the list keeps still.
        let right = ui::motion::swap(
            "inbox-preview",
            self.inbox_ui.sel,
            ui::motion::Enter::fade(),
            div().flex_1().min_w_0().h_full().flex().child(right),
        );
        let menu = self.render_inbox_menu(cx);
        let picker = self.render_reaction_picker(cx);
        let toast = self.render_inbox_toast(cx);
        div()
            .id("inbox")
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .flex()
            .bg(t.colors.canvas)
            .child(list)
            .when(!self.nav.phone(), |d| d.child(right))
            .children(menu)
            .children(picker)
            .children(toast)
            .into_any_element()
    }

    fn render_inbox_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let unread = self.unread_count();
        let msg = if self.inbox_total() == 0 {
            i18n::t(i18n::MAC_LISTS_NO_NOTIFICATIONS).to_string()
        } else if unread == 0 {
            i18n::t(i18n::MAC_LISTS_YOU_RE_ALL_CAUGHT_UP).to_string()
        } else if unread == 1 {
            i18n::t(i18n::MAC_LISTS_ONE_UNREAD).to_string()
        } else {
            i18n::fill(i18n::t(i18n::MAC_LISTS_N_UNREAD), "unread", unread)
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(15.))
            // Vertical centre of the illustration group sits at 45% of the pane.
            .pb(px(22.))
            .child(icon("inbox-tray", 105.5, t.colors.text_secondary).h(px(110.)))
            .child(
                div()
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .child(msg),
            )
            .into_any_element()
    }

    fn hdr_btn(
        &self,
        id: &'static str,
        name: &'static str,
        on: bool,
        tp: &'static str,
        key: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(tp)
            .size(px(metrics::CONTROL_H))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .when(on, |d| d.bg(t.colors.control_active))
            .hover_bg(t.colors.control_hover, px(metrics::CONTROL_H / 2.))
            .tooltip_with_shortcut(tp, key)
            .child(ui::trigger_bounds(id))
            .child(icon(name, 14., t.colors.text_tertiary))
    }

    fn render_inbox_toast(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx);
        let u = self.inbox_ui.undo.clone()?;
        if u.at.elapsed().as_secs() >= 5 {
            return None;
        }
        let shown_since = u.at;
        let card = div()
            .absolute()
            .right(px(30.))
            .bottom(px(33.))
            .w(px(384.))
            .h(px(44.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(t.radii.lg)
            .bg(t.colors.popover)
            .border_1()
            .border_color(t.colors.border_strong)
            .shadow_lg()
            .text_size(t.text.body)
            .text_color(t.colors.text)
            .child(icon("archive", 16., t.colors.text_secondary))
            .child(div().flex_1().child(u.text))
            .child(
                div()
                    .id("toast-undo")
                    .pressable(i18n::t(i18n::MAC_LISTS_UNDO))
                    .cursor_pointer()
                    .text_color(t.colors.text)
                    .hover(|d| d.text_color(t.colors.text_secondary))
                    .child(i18n::t(i18n::MAC_LISTS_UNDO))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.undo_inbox_dismiss(cx)),
                    ),
            )
            .child(
                icon_btn("toast-x", "x", cx)
                    .accessibility_label(i18n::t(i18n::MAC_LISTS_DISMISS))
                    .size(px(20.))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.inbox_ui.undo = None;
                        cx.notify();
                    })),
            );
        Some(
            ui::motion::swap(
                "inbox-toast",
                shown_since,
                ui::motion::Enter::from_right(),
                card,
            )
            .on_mount()
            .into_any_element(),
        )
    }
}
