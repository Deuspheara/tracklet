//! Workspace switcher: dropdown under the sidebar header listing the account's workspaces,
//! workspace settings shortcuts, "Create workspace" and "Log out" (a `ui::nav_menu`).
//!
//! Owns: `render_workspace_switcher`. State: `NavState::{ws_menu, workspaces}`; actions in `app/actions/shell.rs`.
//! Entry points: called from the sidebar header. Dismiss: outside click, Esc, or `Cmd-Alt-W` again.
use super::*;

impl Tracklet {
    /// The open dropdown, or `None` when closed.
    pub(crate) fn render_workspace_switcher(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.nav.ws_menu {
            return None;
        }
        let t = theme(cx);
        let current = self.workspace_id();
        let mut list = self.nav.workspaces.clone();
        if list.is_empty() {
            // Not fetched yet (or offline): at least show the current workspace.
            list.push(WorkspaceInfo {
                id: current,
                slug: String::new(),
                name: self.lookup.workspace_name.clone(),
            });
        }
        let row = |id: (&'static str, usize),
                   ic: &'static str,
                   label: String,
                   trailing: Option<AnyElement>| {
            div()
                .id(id)
                .h(px(metrics::PICKER_ROW_H))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(t.radii.md)
                .text_size(t.text.body)
                .text_color(t.colors.text)
                .cursor_pointer()
                .child(icon(ic, 14., t.colors.text_meta))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(label),
                )
                .children(trailing)
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("ws-{}", id.0)))
                })
        };
        let header = div()
            .px(px(8.))
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .text_size(t.text.small)
            .text_color(t.colors.text_meta)
            .child("Workspaces");
        let mut workspaces = vec![];
        for (i, w) in list.iter().enumerate() {
            let id = w.id;
            let on = id == current;
            let initial = w.name.chars().next().unwrap_or('T').to_string();
            let content = div()
                .id(("ws-row", i))
                .h(px(metrics::PICKER_ROW_H))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(t.radii.md)
                .text_size(t.text.body)
                .text_color(t.colors.text)
                .cursor_pointer()
                .child(
                    div()
                        .size(px(18.))
                        .rounded(px(5.))
                        .bg(avatar_color(&w.name))
                        .text_size(px(10.))
                        .text_color(t.colors.accent_fg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(initial),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(w.name.clone()),
                )
                .when(on, |d| d.child(icon("check", 14., t.colors.text_secondary)));
            let switch =
                shared::popover::dismiss_with(cx, move |this, _, cx| this.switch_workspace(id, cx));
            workspaces.push(
                ui::NavItem::new(content, switch)
                    .choice(on)
                    .label(w.name.clone()),
            );
        }
        let rule = t.colors.border_subtle;
        let sep = move || div().my(px(4.)).h(px(1.)).flex_none().bg(rule);
        let pages = [
            ("Preferences", SettingsPage::Preferences),
            ("Workspace settings", SettingsPage::Workspace),
            ("Members", SettingsPage::Members),
            ("Teams", SettingsPage::Teams),
            ("Labels", SettingsPage::Labels),
            ("Templates", SettingsPage::Templates),
            ("API tokens", SettingsPage::Tokens),
            ("Connect agents", SettingsPage::Connect),
            ("Agent actions", SettingsPage::AgentActions),
        ];
        let mut settings = vec![];
        for (label, page) in pages {
            let content = row(
                ("ws-menu-item", page as usize),
                "settings",
                label.into(),
                None,
            );
            let open = shared::popover::dismiss_with(cx, move |this, window, cx| {
                this.nav.ws_menu = false;
                this.open_settings_page(page, window, cx)
            });
            settings.push(ui::NavItem::new(content, open).label(label));
        }
        let hint = ui::kbd("⌥⌘W", cx).into_any_element();
        let content = row(
            ("ws-create", 0),
            "plus",
            "Create workspace…".into(),
            Some(hint),
        );
        let create = ui::NavItem::new(
            content,
            shared::popover::dismiss_with(cx, |this, _, cx| this.new_workspace(cx)),
        )
        .label("Create workspace");
        let content = row(("ws-sign-out", 0), "log-out", "Log out".into(), None);
        let sign_out = ui::NavItem::new(
            content,
            shared::popover::dismiss_with(cx, |this, _, cx| this.sign_out(cx)),
        )
        .label("Log out");
        let anchor = shared::popover::trigger(cx, "ws-menu-hit")?;
        Some(
            ui::nav_menu(
                "ws-switcher",
                "Workspace",
                anchor,
                popover_shell(232., cx).gap(px(1.)),
            )
            .child(header)
            .items(workspaces)
            .child(sep())
            .items(settings)
            .child(sep())
            .item(create)
            .child(sep())
            .item(sign_out)
            .priority(3)
            .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                this.close_workspace_menu(cx)
            }))
            .into_any_element(),
        )
    }
}
