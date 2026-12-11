//! Inbox menus: ellipsis, display options, type filter and snooze presets, all `ui::nav_menu`s.
//! Owns: `menu_row`, `render_inbox_menu`.
//! Depends on: `state::InboxMenu`, `actions`, `shared::popover`.
use super::*;
use crate::i18n;
use gpui::{App, Bounds, Pixels};

/// A long list of filter values (projects) scrolls beyond this height.
const VALUES_MAX_H: f32 = 360.;

impl Tracklet {
    // ------------------------------------------------------------------ menus + toast
    fn menu_row(
        &self,
        id: impl Into<gpui::ElementId>,
        lead: Option<AnyElement>,
        label: &str,
        trail: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(t.radii.md)
            .flex_none()
            .cursor_pointer()
            .text_size(t.text.body)
            .text_color(t.colors.text_secondary)
            .children(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label.to_string()),
            )
            .children(trail)
    }

    /// Active header menu (ellipsis, filter, display, snooze), if any.
    pub(super) fn render_inbox_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = self.inbox_ui.menu.map(Some);
        shared::presence::remember("inbox-menu", live.as_ref());
        if live.is_some() {
            return self.render_inbox_menu_live(cx);
        }
        self.render_ghost(
            "inbox-menu",
            ui::motion::EXIT_FAST,
            cx,
            |this, m: Option<InboxMenu>| this.inbox_ui.menu = m,
            |this| this.inbox_ui.menu.take(),
            |this, cx| this.render_inbox_menu_live(cx),
        )
    }

    fn render_inbox_menu_live(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.inbox_ui.menu?;
        let (key, align) = match m {
            InboxMenu::Ellipsis => ("inbox-more", ui::Align::Start),
            InboxMenu::Filter | InboxMenu::FilterBy(_) => ("inbox-filter", ui::Align::End),
            InboxMenu::Display => ("inbox-display", ui::Align::End),
            InboxMenu::Snooze => ("pv-snooze", ui::Align::End),
            InboxMenu::Priority => ("inbox-priority", ui::Align::End),
        };
        let anchor = shared::popover::trigger(cx, key)?;
        let menu = match m {
            InboxMenu::Ellipsis => self.inbox_more_menu(anchor, cx),
            InboxMenu::Filter => self.inbox_filter_menu(anchor, cx),
            InboxMenu::FilterBy(dim) => self.inbox_values_menu(anchor, dim, cx),
            InboxMenu::Display => self.inbox_display_menu(anchor, cx),
            InboxMenu::Snooze => self.inbox_snooze_menu(anchor, cx),
            InboxMenu::Priority => self.inbox_priority_menu(anchor, cx),
        };
        Some(
            menu.align(align)
                .page(format!("{m:?}"))
                .exit(shared::popover::exit_dur())
                .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                    this.inbox_ui.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// A menu row acting on the screen.
    fn menu_action(
        row: gpui::Stateful<gpui::Div>,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> ui::NavItem {
        ui::NavItem::new(
            row,
            shared::popover::dismiss_with(cx, move |this, _, cx| run(this, cx)),
        )
    }

    fn menu_icon(name: &'static str, cx: &App) -> AnyElement {
        icon(name, 14., theme(cx).colors.text_tertiary).into_any_element()
    }

    /// Title row of a menu, with its shortcut keycap.
    fn menu_title(title: &'static str, key: &'static str, cx: &App) -> gpui::Div {
        let t = theme(cx);
        div()
            .h(px(32.))
            .flex_none()
            .px(px(8.))
            .flex()
            .items_center()
            .text_size(t.text.body)
            .text_color(t.colors.text_tertiary)
            .child(div().flex_1().child(title))
            .child(shortcut_chip(key, cx))
    }

    fn inbox_more_menu(&self, anchor: Bounds<Pixels>, cx: &mut Context<Self>) -> ui::NavMenu {
        let check = Self::menu_icon("check", cx);
        let trash = Self::menu_icon("trash-2", cx);
        let read = self.menu_row(
            "m-read",
            Some(check),
            i18n::t(i18n::MAC_LISTS_MARK_ALL_AS_READ),
            None,
            cx,
        );
        let del = self.menu_row(
            "m-del",
            Some(trash),
            i18n::t(i18n::MAC_LISTS_DELETE_ALL_READ),
            None,
            cx,
        );
        ui::nav_menu(
            "inbox-menu",
            i18n::t(i18n::MAC_LISTS_NOTIFICATION_ACTIONS),
            anchor,
            popover_shell(220., cx),
        )
        .item(
            Self::menu_action(read, cx, |this, cx| this.inbox_mark_all_read(cx))
                .label(i18n::t(i18n::MAC_LISTS_MARK_ALL_AS_READ)),
        )
        .item(
            Self::menu_action(del, cx, |this, cx| this.inbox_clear_read(cx))
                .label(i18n::t(i18n::MAC_LISTS_DELETE_ALL_READ)),
        )
    }

    fn inbox_filter_menu(&self, anchor: Bounds<Pixels>, cx: &mut Context<Self>) -> ui::NavMenu {
        let panel = popover_shell(206., cx);
        let mut menu = ui::nav_menu(
            "inbox-menu",
            i18n::t(i18n::MAC_LISTS_FILTER_NOTIFICATIONS_BY),
            anchor,
            panel,
        )
        .child(Self::menu_title(
            i18n::t(i18n::MAC_LISTS_FILTER_NOTIFICATIONS_BY2),
            "F",
            cx,
        ));
        for dim in FilterDim::ALL {
            let lead = Self::menu_icon(dim.icon(), cx);
            let chevron = Self::menu_icon("chevron-right", cx);
            let row = self.menu_row(dim.title(), Some(lead), dim.title(), Some(chevron), cx);
            let item = Self::menu_action(row, cx, move |this, cx| {
                this.inbox_ui.menu = Some(InboxMenu::FilterBy(dim));
                cx.notify();
            });
            menu = menu.item(item.submenu().label(dim.title()));
        }
        menu
    }

    fn inbox_values_menu(
        &self,
        anchor: Bounds<Pixels>,
        dim: FilterDim,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let panel = popover_shell(206., cx);
        let mut menu = ui::nav_menu("inbox-menu", dim.title(), anchor, panel)
            .max_height(px(VALUES_MAX_H))
            .on_back(shared::popover::dismiss_with(cx, |this, _, cx| {
                this.inbox_ui.menu = Some(InboxMenu::Filter);
                cx.notify();
            }));
        let picked = self.inbox_ui.filters.picked(dim);
        for (i, (value, label)) in dim.choices(&self.lookup).into_iter().enumerate() {
            let on = picked == Some(value);
            let check = on.then(|| Self::menu_icon("check", cx));
            let row = self
                .menu_row(("f-value", i), None, &label, check, cx)
                .when(on, |d| d.text_color(theme(cx).colors.text));
            // Picking the active value again clears the filter.
            let item = Self::menu_action(row, cx, move |this, cx| {
                this.inbox_ui.filters.toggle(value);
                this.inbox_ui.menu = None;
                this.rebuild_inbox();
                cx.notify();
            });
            menu = menu.item(item.choice(on).label(label));
        }
        menu
    }

    fn inbox_snooze_menu(&self, anchor: Bounds<Pixels>, cx: &mut Context<Self>) -> ui::NavMenu {
        let now = display_now_ms();
        let mut menu = ui::nav_menu(
            "inbox-menu",
            i18n::t(i18n::MAC_LISTS_SNOOZE_UNTIL),
            anchor,
            popover_shell(240., cx),
        )
        .close_key('h')
        .child(Self::menu_title(
            i18n::t(i18n::MAC_LISTS_SNOOZE_UNTIL2),
            "H",
            cx,
        ));
        let options = rules::inbox_snooze_choices(now, crate::platform::utc_offset_ms);
        for (i, (label, until)) in options.into_iter().enumerate() {
            let clock = Self::menu_icon("clock", cx);
            let row = self.menu_row(("snz", i), Some(clock), label, None, cx);
            let item =
                Self::menu_action(row, cx, move |this, cx| this.inbox_snooze_until(until, cx));
            menu = menu.item(item.label(label));
        }
        // A reminder is a new notification later, whatever happens to this one.
        if let Some(issue) = self.inbox_ui.sel.and_then(|n| self.inbox_issue_of(n)) {
            let bell = Self::menu_icon("bell", cx);
            let label = i18n::t(i18n::MAC_LISTS_REMIND_ME_ABOUT_THE_ISSUE);
            let row = self.menu_row("snz-remind", Some(bell), label, None, cx);
            let ask = shared::popover::dismiss_with(cx, move |this, window, cx| {
                this.inbox_ui.menu = None;
                this.open_picker_for(PickerKind::Reminder, vec![issue], window, cx);
            });
            menu = menu.item(ui::NavItem::new(row, ask).label(label));
        }
        menu
    }

    fn inbox_display_menu(&self, anchor: Bounds<Pixels>, cx: &mut Context<Self>) -> ui::NavMenu {
        let t = theme(cx);
        let ui = &self.inbox_ui;
        let (snoozed, read, unread_first, oldest, show_id, show_status) = (
            ui.show_snoozed,
            ui.show_read,
            ui.unread_first,
            ui.oldest_first,
            ui.show_id,
            ui.show_status,
        );
        let order_value = div()
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded_full()
            .border_1()
            .border_color(t.colors.border_strong)
            .text_color(t.colors.text)
            .child(if oldest {
                i18n::t(i18n::MAC_LISTS_OLDEST)
            } else {
                i18n::t(i18n::MAC_LISTS_NEWEST)
            })
            .child(icon("chevron-down", 12., t.colors.text_tertiary))
            .into_any_element();
        let arrows = Self::menu_icon("arrow-down-up", cx);
        let order = self
            .menu_row(
                "order-btn",
                Some(arrows),
                i18n::t(i18n::MAC_LISTS_ORDERING),
                Some(order_value),
                cx,
            )
            .text_size(t.text.small);
        let ordering = if oldest {
            i18n::t(i18n::MAC_LISTS_ORDERING_OLDEST)
        } else {
            i18n::t(i18n::MAC_LISTS_ORDERING_NEWEST)
        };
        let order = Self::menu_action(order, cx, |this, cx| {
            this.inbox_ui.oldest_first = !this.inbox_ui.oldest_first;
            this.rebuild_inbox();
            cx.notify();
        });
        type Flip = fn(&mut InboxUi);
        let flips: [(&str, &str, bool, Flip); 3] = [
            (
                "d-snz",
                i18n::t(i18n::MAC_LISTS_SHOW_SNOOZED2),
                snoozed,
                |u| u.show_snoozed = !u.show_snoozed,
            ),
            ("d-read", i18n::t(i18n::MAC_LISTS_SHOW_READ), read, |u| {
                u.show_read = !u.show_read
            }),
            (
                "d-unr",
                i18n::t(i18n::MAC_LISTS_SHOW_UNREAD_FIRST),
                unread_first,
                |u| u.unread_first = !u.unread_first,
            ),
        ];
        let toggles = flips.map(|(id, label, on, flip)| {
            let switch = ui::components::hollow_switch::hollow_switch(on, cx).into_any_element();
            let row = self
                .menu_row(id, None, label, Some(switch), cx)
                .text_size(t.text.small);
            Self::menu_action(row, cx, move |this, cx| {
                flip(&mut this.inbox_ui);
                this.rebuild_inbox();
                cx.notify();
            })
            .keep_open()
            .checked(on)
            .label(label)
        });
        let chips: [(&str, &str, bool, Flip); 2] = [
            ("p-id", i18n::t(i18n::MAC_LISTS_ID), show_id, |u| {
                u.show_id = !u.show_id
            }),
            (
                "p-st",
                i18n::t(i18n::MAC_LISTS_STATUS_AND_ICON),
                show_status,
                |u| u.show_status = !u.show_status,
            ),
        ];
        let chips = chips.map(|(id, label, on, flip)| {
            let chip = div()
                .id(id)
                .h(px(22.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(t.colors.border_strong)
                .cursor_pointer()
                .text_size(t.text.small)
                .text_color(if on {
                    t.colors.text
                } else {
                    t.colors.text_tertiary
                })
                .when(on, |d| d.bg(t.colors.control_active))
                .child(label);
            Self::menu_action(chip, cx, move |this, cx| {
                flip(&mut this.inbox_ui);
                cx.notify();
            })
            .keep_open()
            .ring()
            .checked(on)
            .label(label)
        });
        let divider = t.colors.border_subtle;
        let caption = div()
            .text_size(t.text.small)
            .text_color(t.colors.text_tertiary)
            .child(i18n::t(i18n::MAC_LISTS_DISPLAY_PROPERTIES));
        let panel = popover_shell(300., cx).p(px(0.));
        ui::nav_menu(
            "inbox-menu",
            i18n::t(i18n::MAC_LISTS_NOTIFICATION_DISPLAY),
            anchor,
            panel,
        )
        .group(vec![order.keep_open().label(ordering)], |rows| {
            div().px(px(8.)).pt(px(8.)).flex_none().children(rows)
        })
        .group(toggles.into_iter().collect(), |rows| {
            div()
                .px(px(8.))
                .py(px(8.))
                .flex_none()
                .flex()
                .flex_col()
                .children(rows)
        })
        .child(div().h(px(1.)).flex_none().bg(divider))
        .group(chips.into_iter().collect(), move |rows| {
            div()
                .p(px(12.))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(caption)
                .child(div().flex().gap(px(6.)).children(rows))
        })
    }
}
