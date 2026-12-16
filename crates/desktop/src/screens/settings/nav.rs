//! Settings left navigation (the workspace menu moved to `shell/switcher.rs`).
//!
//! Owns: `render_settings_nav`.
//! Entry points: `settings_nav` (called from the root render).
//! Depends on: `widgets`.
use super::*;
use crate::i18n;

/// The pages reached from a line of Connections: they keep their address and lead back to it.
pub(crate) fn in_connections(page: SettingsPage) -> bool {
    matches!(
        page,
        SettingsPage::Connect
            | SettingsPage::Github
            | SettingsPage::Webhooks
            | SettingsPage::ConnectedApps
    )
}

impl Tracklet {
    /// Settings nav.
    pub(crate) fn render_settings_nav(
        &mut self,
        page: SettingsPage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                    SettingsPage::Connections,
                    SettingsPage::AgentActions,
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
                let active =
                    *p == page || (*p == SettingsPage::Connections && in_connections(page));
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
                        .child(target.title()),
                );
            }
        }
        col.child(div().flex_1()).into_any_element()
    }
}
