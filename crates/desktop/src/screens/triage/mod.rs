//! The triage page's action bar (above the ordinary issue list, which shows the queue) and the
//! dialog that confirms an action with an optional comment.
//!
//! Owns: `render_triage_bar`, `open_triage_dialog`, `submit_triage_dialog`,
//! `render_triage_dialog`. Entry points: the list header on `View::Triage`; the project dialog
//! host (`Dlg::Triage`), whose chrome and buttons are reused.
//! Depends on: `app/actions/triage.rs`.
use super::*;
use crate::app::{TriageAction, TriageDraft};
use crate::i18n;
use crate::screens::projects::Dlg;
use ui::{BtnKind, FieldState, button, dialog_card, segment, segmented_bar, text_field};

/// Actions of the bar with the key that does each.
const ACTIONS: [(TriageAction, &str, &str); 4] = [
    (TriageAction::Accept, "triage-accept", "1"),
    (TriageAction::Decline, "triage-decline", "2"),
    (TriageAction::Duplicate, "triage-duplicate", "3"),
    (TriageAction::Snooze, "triage-snooze", "H"),
];

impl Tracklet {
    pub(crate) fn render_triage_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let idle = self.triage_targets().is_empty();
        let snoozed_too = self.triage_snoozed_too;
        let mut bar = ui::view_bar();
        for (action, id, key) in ACTIONS {
            bar = bar.child(
                button(id, action.label(), BtnKind::Secondary, idle, cx)
                    .child(ui::kbd(key, cx))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.begin_triage(action, window, cx)
                    })),
            );
        }
        bar.child(div().flex_1())
            .child(
                button(
                    "triage-snoozed",
                    if snoozed_too {
                        i18n::t(i18n::MAC_LISTS_HIDE_SNOOZED)
                    } else {
                        i18n::t(i18n::MAC_LISTS_SHOW_SNOOZED)
                    },
                    BtnKind::Ghost,
                    false,
                    cx,
                )
                .on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_triage_snoozed(cx)),
                ),
            )
            .into_any_element()
    }

    pub(crate) fn open_triage_dialog(
        &mut self,
        action: TriageAction,
        draft: TriageDraft,
        cx: &mut Context<Self>,
    ) {
        self.proj.note.update(cx, |i, cx| i.set_text("", cx));
        self.proj.triage = draft;
        self.proj.error = None;
        self.proj.menu = None;
        self.proj.dlg = Some(Dlg::Triage(action));
        self.proj.focus_pending = true;
        cx.notify();
    }

    pub(crate) fn submit_triage_dialog(&mut self, action: TriageAction, cx: &mut Context<Self>) {
        let note = self.proj.note.read(cx).text().to_string();
        let draft = std::mem::take(&mut self.proj.triage);
        self.proj.dlg = None;
        self.finish_triage(action, &draft, &note, cx);
        cx.notify();
    }

    pub(crate) fn render_triage_dialog(
        &mut self,
        action: TriageAction,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let draft = self.proj.triage.clone();
        let focused = self.proj.note.read(cx).is_focused(window);
        let what = match draft.ids[..] {
            [one] => self.identifier_of(one),
            _ => i18n::fill(i18n::t(i18n::MAC_LISTS_N_ISSUES), "n", draft.ids.len()),
        };
        let title = match draft.original {
            Some(original) => i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_LISTS_MARK_DUPLICATE), "what", &what),
                "ident",
                self.identifier_of(original),
            ),
            None => format!("{} {what}", action.label()),
        };
        let times = (action == TriageAction::Snooze).then(|| {
            let mut bar = segmented_bar("seg-triage-snooze", cx);
            for (i, (days, name)) in rules::TRIAGE_SNOOZE_DAYS.into_iter().enumerate() {
                let name = match days {
                    1 => i18n::t(i18n::MAC_LISTS_SNOOZE_TOMORROW),
                    3 => i18n::t(i18n::MAC_LISTS_SNOOZE3_DAYS),
                    7 => i18n::t(i18n::MAC_LISTS_SNOOZE_WEEK),
                    30 => i18n::t(i18n::MAC_LISTS_SNOOZE_MONTH),
                    _ => name,
                };
                let seg = segment(("triage-snooze-for", i), name, draft.days == days, cx);
                bar = bar.child(
                    seg.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.proj.triage.days = days;
                        cx.notify();
                    })),
                );
            }
            div()
                .child(self.dlg_label(i18n::t(i18n::MAC_LISTS_UNTIL), cx))
                .child(bar)
        });
        let says = match action {
            TriageAction::Accept => i18n::t(i18n::MAC_LISTS_TRIAGE_ACCEPT),
            TriageAction::Decline => i18n::t(i18n::MAC_LISTS_TRIAGE_DECLINE),
            TriageAction::Duplicate => i18n::t(i18n::MAC_LISTS_TRIAGE_DUPLICATE),
            TriageAction::Snooze => i18n::t(i18n::MAC_LISTS_TRIAGE_SNOOZE),
        };
        dialog_card(480., title, self.dlg_close_button(cx), cx)
            .child(
                div()
                    .p(px(20.))
                    .pt(px(6.))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(says),
                    )
                    .children(times)
                    .child(self.dlg_label(i18n::t(i18n::MAC_LISTS_COMMENT), cx))
                    .child(text_field(
                        "triage-note",
                        focused,
                        &self.proj.note,
                        None,
                        None,
                        FieldState::default(),
                        None,
                        cx,
                    ))
                    .child(self.dlg_footer(None, action.label(), BtnKind::Primary, false, cx)),
            )
            .into_any_element()
    }
}
