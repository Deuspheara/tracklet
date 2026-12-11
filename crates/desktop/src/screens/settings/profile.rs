//! Profile settings page (name, avatar, account deletion).
//!
//! Owns: `Tracklet::render_profile_page`.
//! Entry points: `profile_page`.
//! Depends on: `widgets`, `state`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Profile page.
    pub(crate) fn render_profile_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let me = l.users.get(&self.me).cloned();
        let (name, email) = me.map(|u| (u.name, u.email)).unwrap_or_default();
        let draft = self
            .settings
            .prof_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let dirty = !draft.is_empty() && draft != name;
        let email_input = email.clone();
        let body =
            div()
                .child(section_head(
                    i18n::t(i18n::MAC_SETTINGS_YOUR_PROFILE),
                    Some(i18n::t(
                        i18n::MAC_SETTINGS_SHOWN_TO_EVERYONE_IN_YOUR_WORKSPACE,
                    )),
                    cx,
                ))
                .child(card(
                    vec![
                        self.render_avatar_picker(cx),
                        div()
                            .p(px(12.))
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(avatar(&name, false, 40.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(t.text.title)
                                            .font_weight(FontWeight(500.))
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(t.text.body)
                                            .text_color(t.colors.text_tertiary)
                                            .child(email.clone()),
                                    ),
                            )
                            .into_any_element(),
                        div()
                            .p(px(12.))
                            .child(label_text(i18n::t(i18n::MAC_SETTINGS_FULL_NAME), cx))
                            .child(text_field(
                                "prof-name",
                                self.settings.prof_name.focused,
                                &self.settings.prof_name.input,
                                None,
                                None,
                                FieldState::default(),
                                None,
                                cx,
                            ))
                            .child(
                                div()
                                    .mt(px(16.))
                                    .child(label_text(i18n::t(i18n::MAC_SETTINGS_EMAIL), cx)),
                            )
                            .child(
                                div()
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
                                    .child(email_input),
                            )
                            .child(
                                div()
                                    .mt(px(6.))
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .child(i18n::t(i18n::MAC_SETTINGS_YOUR_EMAIL_IS_YOUR_SIGN_IN)),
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
                        .justify_end()
                        .children(dirty.then(|| {
                            button(
                                "prof-save",
                                i18n::t(i18n::MAC_SETTINGS_SAVE_CHANGES),
                                BtnKind::Primary,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.settings_save_profile(cx),
                            ))
                        })),
                )
                .child(section_head(
                    i18n::t(i18n::MAC_SETTINGS_DELETE_ACCOUNT),
                    None,
                    cx,
                ))
                .child(card(
                    vec![
                        setting_row(
                            i18n::t(i18n::MAC_SETTINGS_DELETE_YOUR_ACCOUNT),
                            Some(i18n::t(
                                i18n::MAC_SETTINGS_REMOVES_YOU_FROM_EVERY_WORKSPACE_THIS,
                            )),
                            button(
                                "prof-delete",
                                i18n::t(i18n::MAC_SETTINGS_DELETE_ACCOUNT2),
                                BtnKind::Danger,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.open_remote_confirm(Confirm::DeleteAccount, cx)
                            }))
                            .into_any_element(),
                            cx,
                        )
                        .into_any_element(),
                    ],
                    cx,
                ));
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_PROFILE),
            true,
            body.into_any_element(),
            cx,
        )
    }
}
