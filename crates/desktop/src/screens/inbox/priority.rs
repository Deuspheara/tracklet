//! The inbox tabs (All, Priority, Other) and the menu that says what Priority holds.
//! Owns: `render_inbox_tabs`, `inbox_priority_menu`, `set_inbox_tab`, `change_priority_rule`.
//! Depends on: `data::{InboxTab, PriorityRule}`; the rule is saved with the preferences.
use super::*;
use crate::i18n;
use gpui::{Bounds, Pixels};
use row::kind_label;

/// The kinds that can be put in Priority, in menu order.
const KINDS: [i64; 7] = [
    KIND_ASSIGNED,
    KIND_MENTION,
    KIND_COMMENT,
    KIND_STATUS,
    KIND_COMPLETED,
    KIND_REACTION,
    KIND_REMINDER,
];

impl Tracklet {
    pub(crate) fn set_inbox_tab(&mut self, tab: InboxTab, cx: &mut Context<Self>) {
        self.inbox_ui.tab = tab;
        // What is selected may belong to another tab.
        self.inbox_ui.sel = None;
        self.rebuild_inbox();
        cx.notify();
    }

    pub(crate) fn change_priority_rule(
        &mut self,
        change: impl FnOnce(&mut PriorityRule),
        cx: &mut Context<Self>,
    ) {
        self.settings_set_pref(|p| change(&mut p.inbox_priority), cx);
        self.rebuild_inbox();
    }

    pub(super) fn render_inbox_tabs(
        &self,
        controls: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = InboxTab::ALL.into_iter().enumerate().map(|(i, tab)| {
            tab_button(("inbox-tab", i), tab.label(), self.inbox_ui.tab == tab, cx)
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("inbox-tab-{}", tab.label())))
                })
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.set_inbox_tab(tab, cx)),
                )
        });
        let tabs = ui::tab_row(cx).children(tabs);
        let rules = self
            .hdr_btn(
                "inbox-priority",
                "target",
                self.inbox_ui.menu == Some(InboxMenu::Priority),
                i18n::t(i18n::MAC_LISTS_WHAT_PRIORITY_HOLDS),
                None,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.inbox_open_menu(InboxMenu::Priority, cx)
            }));
        ui::view_bar()
            .child(tabs)
            .child(div().flex_1())
            .child(rules)
            .children(controls)
            .into_any_element()
    }

    pub(super) fn inbox_priority_menu(
        &self,
        anchor: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let t = theme(cx);
        let rule = self.settings.prefs.inbox_priority.clone();
        let mut menu = ui::nav_menu(
            "inbox-menu",
            i18n::t(i18n::MAC_LISTS_PRIORITY_HOLDS),
            anchor,
            popover_shell(260., cx),
        )
        .child(
            div()
                .h(px(28.))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .text_size(t.text.micro)
                .text_color(t.colors.text_tertiary)
                .child(i18n::t(i18n::MAC_LISTS_PRIORITY_HOLDS)),
        );
        let kinds = KINDS.map(|k| (kind_label(k), rule.kinds.contains(&k)));
        let extra = [
            (i18n::t(i18n::MAC_LISTS_AGENTS_COUNT_TOO), rule.agents),
            (
                i18n::t(i18n::MAC_LISTS_ANYTHING_ABOUT_URGENT_ISSUES),
                rule.urgent,
            ),
        ];
        for (i, (label, on)) in kinds.into_iter().chain(extra).enumerate() {
            let row = menu_row(("prio", i), false, cx)
                .child(div().flex_1().child(label))
                .child(picker_checkbox(on, cx));
            let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.change_priority_rule(
                    |r| match KINDS.get(i) {
                        Some(k) => {
                            if !r.kinds.remove(k) {
                                r.kinds.insert(*k);
                            }
                        }
                        None if i == KINDS.len() => r.agents = !r.agents,
                        None => r.urgent = !r.urgent,
                    },
                    cx,
                );
            });
            let item = ui::NavItem::new(row, flip).keep_open().checked(on);
            menu = menu.item(item.label(label));
        }
        menu
    }
}
