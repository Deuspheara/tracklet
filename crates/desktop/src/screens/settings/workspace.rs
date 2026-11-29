//! Workspace settings page (name, URL, danger zone).
//!
//! Owns: `Tracklet::render_workspace_page`.
//! Entry points: `workspace_page`.
//! Depends on: `widgets`, `state`.
use super::*;

/// Width of the fields beside their names.
const FIELD_W: f32 = 320.;

impl Tracklet {
    /// Workspace page.
    pub(crate) fn render_workspace_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let (ws, slug) = self.sync.read(|c| {
            let r = c.pool.all(ModelKind::Workspace).next();
            (
                r.map(|r| r.id).unwrap_or_default(),
                r.map(|r| r.str("slug").to_string()).unwrap_or_default(),
            )
        });
        let draft = self
            .settings
            .ws_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let dirty = !draft.is_empty() && draft != self.lookup.workspace_name;
        let am_admin = self.settings_my_role() >= ROLE_ADMIN;
        let ro = |text: String, cx: &App| {
            let t = theme(cx);
            div()
                .w(px(FIELD_W))
                .h(px(32.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(t.radii.md)
                .border_1()
                .border_color(t.colors.border_strong)
                .bg(t.colors.control)
                .opacity(0.5)
                .text_size(t.text.body)
                .child(text)
        };
        let body = div()
            .child(section_head(
                "General",
                Some("Name and address of your workspace."),
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        "Workspace name",
                        None,
                        div()
                            .w(px(FIELD_W))
                            .child(text_field(
                                "ws-name",
                                self.settings.ws_name.focused,
                                &self.settings.ws_name.input,
                                None,
                                None,
                                FieldState {
                                    error: false,
                                    disabled: !am_admin,
                                },
                                None,
                                cx,
                            ))
                            .into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        "URL",
                        None,
                        ro(format!("tracklet.app/{slug}"), cx).into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        "Workspace ID",
                        None,
                        ro(ws.to_string(), cx).into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ))
            .child(
                div()
                    .mt(px(16.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(if am_admin {
                                ""
                            } else {
                                "Only admins can edit the workspace."
                            }),
                    )
                    .children((dirty && am_admin).then(|| {
                        button("ws-save", "Save changes", BtnKind::Primary, false, cx).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.settings_save_workspace(cx)
                            }),
                        )
                    })),
            );
        let body = body
            .child(section_head(
                "Import and export",
                Some("Bring issues in from a CSV file, or take them out."),
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        "Import issues",
                        Some("Linear\u{2019}s CSV columns are recognised"),
                        button(
                            "ws-import",
                            "Import CSV\u{2026}",
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_import(window, cx)
                        }))
                        .into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        "Export issues",
                        Some("Every issue you can read, archived ones included"),
                        button(
                            "ws-export",
                            "Export CSV\u{2026}",
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.export_workspace(cx)),
                        )
                        .into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ));
        self.render_settings_frame("Workspace", true, body.into_any_element(), cx)
    }
}
