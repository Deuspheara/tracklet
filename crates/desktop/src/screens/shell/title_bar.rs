//! The strip across the top of the window, where the system title bar stood: room for the macOS
//! window buttons, the sidebar toggle, back / forward, and the tabs. Its empty parts move the
//! window. With the sidebar hidden, search and new issue stand here too.
//!
//! Owns: `render_title_bar`.
//! Entry points: called from the root view on every screen.
//! Depends on: `tab_strip`, `nav_bar` (`nav_button`), `ui::window_drag_area`.
use super::SIDE_X;
use super::*;
use crate::i18n;

/// Space left of the first control: the window buttons', except in full screen (they are hidden)
/// and off macOS.
fn lights_room(window: &Window) -> f32 {
    if cfg!(target_os = "macos") && !window.is_fullscreen() {
        metrics::LIGHTS_W
    } else {
        SIDE_X - 4.
    }
}

impl Tracklet {
    /// The strip. Its left part is as wide as the sidebar showing, so the tabs start at the
    /// page's edge.
    pub(crate) fn render_title_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sidebar_w = self.nav.sidebar_width_now();
        // The sidebar is gone, and its search and compose buttons with it.
        let compose = sidebar_w <= 0.5 && !matches!(self.view, View::Settings(_));
        let toggle = self
            .nav_button("sidebar-toggle", "panel-left", true, false, cx)
            .tooltip_with_shortcut(
                if self.nav.sidebar_collapsed {
                    i18n::t(i18n::MAC_SHELL_SHOW_SIDEBAR)
                } else {
                    i18n::t(i18n::MAC_SHELL_HIDE_SIDEBAR)
                },
                Some("["),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_sidebar(cx)));
        let can_back = self.nav.history.can_back();
        let back = self
            .nav_button("nav-back", "chevron-left", can_back, false, cx)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_BACK), Some("⌘["))
            .when(can_back, |d| {
                d.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.go_back(window, cx)))
            });
        let can_forward = self.nav.history.can_forward();
        let forward = self
            .nav_button("nav-forward", "chevron-right", can_forward, false, cx)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_FORWARD), Some("⌘]"))
            .when(can_forward, |d| {
                d.on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.go_forward(window, cx)),
                )
            });
        let group = || ui::window_drag_blocker(div().flex().flex_none().items_center().gap(px(2.)));
        let mut history = group().child(back).child(forward);
        if compose {
            let search = self
                .nav_button("bar-search", "search", true, self.view == View::Search, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_SEARCH), Some("/"))
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.open_search(window, cx)),
                );
            let new = self
                .nav_button("bar-new-issue", "square-pen", true, false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_NEW_ISSUE), Some("C"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_create(None, window, cx)
                }));
            history = history.child(div().w(px(6.))).child(search).child(new);
        }
        let left = div()
            .flex_none()
            .min_w(px(sidebar_w))
            .h_full()
            .pl(px(lights_room(window)))
            .pr(px(if compose { 8. } else { SIDE_X }))
            .flex()
            .items_center()
            .child(group().child(toggle))
            .child(div().flex_1().min_w(px(2.)))
            .child(history);
        let tabs = self.render_tab_strip(cx);
        ui::window_drag_area(div().id("title-bar"))
            .relative()
            .h(px(metrics::TITLE_BAR_H))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .child(left)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pr(px(metrics::INSET))
                    .flex()
                    .items_center()
                    .children(tabs),
            )
            .children(ui::stand_in_lights(cx))
            .into_any_element()
    }
}
