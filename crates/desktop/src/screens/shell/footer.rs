//! Sidebar footer: help button and the connection indicator.
//!
//! Owns: `render_sidebar_footer`.
//! Entry points: called from `render_sidebar`.
//! Depends on: `empty_states` (`render_conn_pill`).
use super::SIDE_X;
use super::*;
use crate::i18n;

impl Tracklet {
    /// Bottom row of the sidebar: help button and sync/connection pill.
    pub(crate) fn render_sidebar_footer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let t = theme(cx);
        // Synced: the connection pill would only say "all fine", so show the workspace role instead.
        let conn_pill = if self.conn_is_synced() {
            self.render_role_pill(cx)
        } else {
            self.render_conn_pill(cx)
        };
        div()
            .pl(px(SIDE_X + 2.))
            .pr(px(SIDE_X))
            .h(px(28.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.nav_text)
            .child(
                div()
                    .id("help-btn")
                    .pressable(i18n::t(i18n::MAC_SHELL_HELP))
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(t.colors.border_strong)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, px(12.))
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_HELP), Some("?"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_help(HelpPage::Help, window, cx)
                    }))
                    .child(icon("circle-help", 14., t.colors.nav_text)),
            )
            .child(conn_pill)
            .child(div().flex_1())
    }

    /// Neutral pill with the member's workspace role (Owner / Admin / Member).
    fn render_role_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let role = match self.settings_my_role() {
            r if r >= model::ROLE_OWNER => i18n::t(i18n::MAC_SHELL_OWNER),
            r if r >= model::ROLE_ADMIN => i18n::t(i18n::MAC_SHELL_ADMIN),
            _ => i18n::t(i18n::MAC_SHELL_MEMBER),
        };
        div()
            .id("role-pill")
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(t.colors.border_strong)
            .child(role)
            .into_any_element()
    }
}
