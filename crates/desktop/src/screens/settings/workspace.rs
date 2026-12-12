//! Workspace settings page (name, URL, import and export).
//!
//! Owns: `Tracklet::render_workspace_page`.
//! Entry points: `workspace_page`.
//! Depends on: `widgets`, `state`.
use super::*;
use crate::i18n;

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
                i18n::t(i18n::MAC_SETTINGS_GENERAL),
                Some(i18n::t(
                    i18n::MAC_SETTINGS_NAME_AND_ADDRESS_OF_YOUR_WORKSPACE,
                )),
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_WORKSPACE_NAME),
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
                        i18n::t(i18n::MAC_SETTINGS_URL),
                        None,
                        ro(format!("tracklet.app/{slug}"), cx).into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_WORKSPACE_ID),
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
                                i18n::t(i18n::MAC_SETTINGS_ONLY_ADMINS_CAN_EDIT_THE_WORKSPACE)
                            }),
                    )
                    .children((dirty && am_admin).then(|| {
                        button(
                            "ws-save",
                            i18n::t(i18n::MAC_SETTINGS_SAVE_CHANGES),
                            BtnKind::Primary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| this.settings_save_workspace(cx),
                        ))
                    })),
            );
        let jira = self.render_jira_row(am_admin, cx).into_any_element();
        let body = body
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_IMPORT_AND_EXPORT),
                Some(i18n::t(i18n::MAC_SETTINGS_BRING_ISSUES_IN_FROM_ACSV)),
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_IMPORT_ISSUES),
                        Some(&i18n::fill(
                            i18n::t(i18n::MAC_SETTINGS_IMPORT_COLUMNS_RECOGNISED),
                            "service",
                            "Linear",
                        )),
                        button(
                            "ws-import",
                            i18n::t(i18n::MAC_SETTINGS_IMPORT_CSV),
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
                    jira,
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_EXPORT_ISSUES),
                        Some(i18n::t(
                            i18n::MAC_SETTINGS_EVERY_ISSUE_YOU_CAN_READ_ARCHIVED,
                        )),
                        button(
                            "ws-export",
                            i18n::t(i18n::MAC_SETTINGS_EXPORT_CSV2),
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
            ))
            .children(am_admin.then(|| self.render_jira_runs(cx)));
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_WORKSPACE),
            true,
            body.into_any_element(),
            cx,
        )
    }
}
