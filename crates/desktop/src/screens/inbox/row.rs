//! Inbox list row and its label helpers.
//! Owns: `render_inbox_row`, `kind_label`, `ago_long`.
//! Depends on: `state::NRow`.
use super::*;
use crate::i18n;
use crate::screens::shared::layout_probe::lq_block;

/// Section label for a notification kind.
pub(super) fn kind_label(k: i64) -> &'static str {
    match k {
        KIND_ASSIGNED => i18n::t(i18n::MAC_LISTS_ASSIGNED_TO_YOU),
        KIND_MENTION => i18n::t(i18n::MAC_LISTS_MENTIONS),
        KIND_STATUS => i18n::t(i18n::MAC_LISTS_STATUS_CHANGES),
        KIND_COMMENT => i18n::t(i18n::MAC_LISTS_COMMENTS),
        KIND_REACTION => i18n::t(i18n::MAC_LISTS_REACTIONS),
        KIND_REMINDER => i18n::t(i18n::MAC_LISTS_REMINDERS),
        KIND_DOCUMENT => i18n::t(i18n::MAC_LISTS_DOCUMENTS),
        _ => i18n::t(i18n::MAC_LISTS_COMPLETED),
    }
}

/// Relative time such as `3h ago`.
pub(super) fn ago_long(ms: i64) -> String {
    let d = (display_now_ms() - ms).max(0) / 1000;
    match d {
        0..=59 => i18n::t(i18n::MAC_LISTS_JUST_NOW).to_string(),
        60..=3599 => i18n::fill(i18n::t(i18n::MAC_LISTS_MIN_AGO), "n", (d + 30) / 60),
        3600..=86_399 => i18n::fill(i18n::t(i18n::MAC_LISTS_H_AGO), "n", d / 3600),
        _ => i18n::fill(i18n::t(i18n::MAC_LISTS_D_AGO), "n", d / 86_400),
    }
}

impl Tracklet {
    /// One notification row.
    pub(super) fn render_inbox_row(&self, i: usize, r: NRow, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let nid = r.id;
        let selected = self.inbox_ui.sel == Some(nid);
        let reminder = r.kind == KIND_REMINDER;
        let title_color = if r.unread {
            t.colors.text
        } else {
            t.colors.text_tertiary
        };
        // Unread dot: accent one step deeper than the badge fill (ref #4c54d0).
        let mut unread_dot = t.colors.accent;
        unread_dot.l *= 0.92;
        unread_dot.s *= 0.9;
        let avatar_el: AnyElement = if reminder {
            div()
                .size(px(38.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.colors.accent_soft)
                .child(icon("alarm-clock", 16., t.colors.accent))
                .into_any_element()
        } else {
            div()
                .relative()
                .size(px(38.))
                .child(avatar(&r.actor, r.actor_agent, 38.))
                .child(
                    div()
                        .absolute()
                        .right(px(-4.))
                        .bottom(px(-4.))
                        .size(px(16.))
                        .rounded_full()
                        .bg(t.colors.canvas)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match r.kind {
                            KIND_COMPLETED | KIND_STATUS => {
                                icon("status-done", 14., t.colors.accent).into_any_element()
                            }
                            KIND_COMMENT => icon("message-circle", 10., t.colors.text_secondary)
                                .into_any_element(),
                            KIND_REACTION => {
                                icon("smile-plus", 10., t.colors.text_secondary).into_any_element()
                            }
                            KIND_DOCUMENT => {
                                icon("file-text", 10., t.colors.text_secondary).into_any_element()
                            }
                            KIND_MENTION => {
                                icon("at-sign", 10., t.colors.text_secondary).into_any_element()
                            }
                            _ => icon("user-plus", 10., t.colors.text_secondary).into_any_element(),
                        }),
                )
                .into_any_element()
        };
        let right_icon: AnyElement = if reminder {
            icon("mail", 14., t.colors.warn).into_any_element()
        } else if let Some((k, c)) = r.state.filter(|_| self.inbox_ui.show_status) {
            status_pop(("inbox-row", r.id), k, c, 14.)
        } else {
            div().size(px(14.)).into_any_element()
        };
        div()
            .id(("notif", i))
            .pressable_selected(
                format!(
                    "{}{}, {}",
                    if r.unread {
                        i18n::t(i18n::MAC_LISTS_UNREAD)
                    } else {
                        ""
                    },
                    r.title,
                    r.sub
                ),
                selected,
            )
            .when(selected, |d| d.aria_active_descendant())
            .children(lq_block("inbox-list", i))
            .group("nrow")
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("inbox-row-{i}")))
            })
            .h(px(ROW_H))
            .flex_none()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .when(selected, |d| d.bg(t.colors.popover_hover))
            .when(!selected, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.select_notification(nid, cx);
                // A phone has no room for the preview: a tap opens the issue.
                if (ev.click_count() >= 2 || this.nav.phone())
                    && let Some(i) = this.inbox_issue_of(nid)
                {
                    this.run_cmd(PaletteCmd::Open(i), window, cx);
                }
            }))
            .child(avatar_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    // The time column overlaps this one by 9 px (ml -9): keep text clear of it.
                    .pr(px(10.))
                    .flex()
                    .flex_col()
                    .self_start()
                    .mt(px(9.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(18.))
                            .gap(px(5.))
                            .when(r.unread, |d| {
                                d.child(
                                    div().size(px(7.)).flex_none().rounded_full().bg(unread_dot),
                                )
                            })
                            .child(
                                ui::truncate_with_tooltip(
                                    ("notif-title", i),
                                    r.title.clone(),
                                    t.text.body,
                                )
                                .text_size(t.text.body)
                                .font_weight(FontWeight(500.))
                                .text_color(title_color),
                            ),
                    )
                    .child(
                        ui::truncate_with_tooltip(("notif-sub", i), r.sub.clone(), t.text.small)
                            .h(px(16.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary),
                    ),
            )
            .child(
                div()
                    .w(px(22.))
                    .ml(px(-9.))
                    .mr(px(1.))
                    .self_start()
                    .mt(px(10.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(3.5))
                    .child(right_icon)
                    .child(
                        div()
                            .relative()
                            .h(px(12.))
                            .w_full()
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .group_hover("nrow", |d| d.opacity(0.))
                                    .child(ago(r.at)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .right_0()
                                    .top(px(-1.))
                                    .flex()
                                    .opacity(0.)
                                    .group_hover("nrow", |d| d.opacity(1.))
                                    .child(
                                        icon_btn(("row-done", i), "check", cx)
                                            .size(px(18.))
                                            .tooltip_with_shortcut(
                                                i18n::t(i18n::MAC_LISTS_MARK_AS_DONE),
                                                crate::keymap::shortcut_for(
                                                    "tracklet::ArchiveSelected",
                                                ),
                                            )
                                            .on_click(cx.listener(
                                                move |this, _: &ClickEvent, _, cx| {
                                                    this.inbox_ui.sel = Some(nid);
                                                    this.archive_notification(cx)
                                                },
                                            )),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
