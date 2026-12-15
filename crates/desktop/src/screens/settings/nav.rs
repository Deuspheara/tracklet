//! Settings left navigation (the workspace menu moved to `shell/switcher.rs`).
//!
//! Owns: `render_settings_nav`.
//! Entry points: `settings_nav` (called from the root render).
//! Depends on: `widgets`.
use super::*;
use crate::i18n;

/// Width of the collapsed settings nav (icons only).
pub(crate) const SETTINGS_RAIL_W: f32 = 48.;

impl Tracklet {
    /// Approvals waiting for the person (known once the Agents page has loaded), for the nav badge.
    fn settings_nav_count(&self, page: SettingsPage) -> usize {
        match page {
            SettingsPage::AgentActions => self
                .settings
                .agents
                .overview
                .items
                .first()
                .map_or(0, |o| o.approvals.len()),
            _ => 0,
        }
    }

    /// Settings nav: full column, or a 48 px icon rail when the sidebar is collapsed.
    pub(crate) fn render_settings_nav(
        &mut self,
        page: SettingsPage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.nav.sidebar_collapsed {
            self.render_settings_rail(page, cx)
        } else {
            self.render_settings_column(page, cx)
        }
    }

    /// Icon-only rail: same pages and order as the column, a dot when something waits.
    fn render_settings_rail(&mut self, page: SettingsPage, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let mut col = div()
            .w(px(SETTINGS_RAIL_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .overflow_hidden()
            .bg(t.colors.window)
            .pt(px(8.))
            .pb(px(8.));
        col = col.child(
            div()
                .id("settings-back")
                .pressable(i18n::t(i18n::MAC_SETTINGS_BACK_TO_APP))
                .size(px(32.))
                .mb(px(8.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(t.radii.md)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.md)
                .focusable()
                .focus_visible(|s| s.bg(t.colors.row_hover))
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.leave_settings(window, cx)),
                )
                .child(icon("chevron-left", metrics::NAV_ICON, t.colors.nav_text)),
        );
        for p in Self::settings_pages() {
            let active = p == page;
            let waiting = self.settings_nav_count(p) > 0;
            col = col.child(
                div()
                    .id(("settings-nav", p as usize))
                    .pressable_selected(p.title(), active)
                    .relative()
                    .size(px(32.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .when(active, |d| d.bg(t.colors.sidebar_active))
                    .when(!active, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
                    .focusable()
                    .focus_visible(|s| s.bg(t.colors.row_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_settings_page(p, window, cx)
                    }))
                    .child(icon(
                        p.icon(),
                        metrics::NAV_ICON,
                        if active {
                            t.colors.text
                        } else {
                            t.colors.nav_text
                        },
                    ))
                    .when(waiting, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(6.))
                                .right(px(6.))
                                .size(px(6.))
                                .rounded_full()
                                .bg(t.colors.accent),
                        )
                    }),
            );
        }
        col.child(div().flex_1()).into_any_element()
    }

    /// Every settings page, in the order of the column.
    fn settings_pages() -> [SettingsPage; 16] {
        [
            SettingsPage::Preferences,
            SettingsPage::Profile,
            SettingsPage::Subscription,
            SettingsPage::Notifications,
            SettingsPage::Connect,
            SettingsPage::AgentActions,
            SettingsPage::ConnectedApps,
            SettingsPage::Labels,
            SettingsPage::Templates,
            SettingsPage::Workspace,
            SettingsPage::Teams,
            SettingsPage::Members,
            SettingsPage::Tokens,
            SettingsPage::Connections,
            SettingsPage::Github,
            SettingsPage::Webhooks,
        ]
    }

    /// Settings column (244 px).
    fn render_settings_column(&mut self, page: SettingsPage, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let mut col = div()
            .w(px(metrics::SIDEBAR_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(t.colors.window)
            .pt(px(8.))
            .pb(px(8.));
        col = col.child(
            div()
                .id("settings-back")
                .pressable(i18n::t(i18n::MAC_SETTINGS_BACK_TO_APP))
                .h(px(metrics::SIDEBAR_ITEM_H))
                .mx(px(14.))
                .mb(px(12.))
                .pl(px(6.))
                .pr(px(6.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .rounded(t.radii.md)
                .cursor_pointer()
                .text_size(t.text.body)
                .text_color(t.colors.nav_text)
                .hover_bg(t.colors.row_hover, t.radii.md)
                .focusable()
                .focus_visible(|s| s.bg(t.colors.row_hover))
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.leave_settings(window, cx)),
                )
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe("settings-back".to_string()))
                })
                .child(icon("chevron-left", metrics::NAV_ICON, t.colors.nav_text))
                .child(i18n::t(i18n::MAC_SETTINGS_BACK_TO_APP)),
        );
        let groups: [(Option<&str>, &[SettingsPage]); 3] = [
            (
                None,
                &[
                    SettingsPage::Preferences,
                    SettingsPage::Profile,
                    SettingsPage::Subscription,
                    SettingsPage::Notifications,
                    SettingsPage::Connect,
                    SettingsPage::AgentActions,
                    SettingsPage::ConnectedApps,
                ],
            ),
            (
                Some(i18n::t(i18n::MAC_SETTINGS_ISSUES)),
                &[SettingsPage::Labels, SettingsPage::Templates],
            ),
            (
                Some(i18n::t(i18n::MAC_SETTINGS_ADMINISTRATION)),
                &[
                    SettingsPage::Workspace,
                    SettingsPage::Teams,
                    SettingsPage::Members,
                    SettingsPage::Tokens,
                    SettingsPage::Connections,
                    SettingsPage::Github,
                    SettingsPage::Webhooks,
                ],
            ),
        ];
        for (head, pages) in groups {
            if let Some(h) = head {
                col = col.child(
                    div()
                        .mx(px(14.))
                        .px(px(6.))
                        .mt(px(8.))
                        .h(px(metrics::SIDEBAR_ITEM_H))
                        .flex_none()
                        .flex()
                        .items_center()
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.nav_text)
                        .child(h.to_string()),
                );
            }
            for p in pages {
                let active = *p == page;
                let target = *p;
                col = col.child(
                    div()
                        .id(("settings-nav", target as usize))
                        .pressable_selected(target.title(), active)
                        .h(px(metrics::SIDEBAR_ITEM_H))
                        .mb(px(metrics::SIDEBAR_PITCH - metrics::SIDEBAR_ITEM_H))
                        .mx(px(14.))
                        .px(px(6.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .rounded(t.radii.md)
                        .cursor_pointer()
                        .text_size(t.text.body)
                        .text_color(if active {
                            t.colors.text
                        } else {
                            t.colors.nav_text
                        })
                        .when(active, |d| d.bg(t.colors.sidebar_active))
                        .when(!active, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
                        .focusable()
                        .focus_visible(|s| s.bg(t.colors.row_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_settings_page(target, window, cx)
                        }))
                        .child(icon(
                            target.icon(),
                            metrics::NAV_ICON,
                            if active {
                                t.colors.text
                            } else {
                                t.colors.nav_text
                            },
                        ))
                        .child(div().flex_1().child(target.title()))
                        .when(self.settings_nav_count(target) > 0, |d| {
                            d.child(ui::badge(self.settings_nav_count(target).to_string(), cx))
                        }),
                );
            }
        }
        col.child(div().flex_1()).into_any_element()
    }
}
