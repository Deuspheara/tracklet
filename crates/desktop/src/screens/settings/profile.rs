//! Profile settings page (name, avatar, account deletion).
//!
//! Owns: `Tracklet::render_profile_page`.
//! Entry points: `profile_page`.
//! Depends on: `widgets`, `state`.
use super::*;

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
        let body = div()
            .child(section_head("Your profile", Some("Shown to everyone in your workspace."), cx))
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
                        .child(label_text("Full name", cx))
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
                        .child(div().mt(px(16.)).child(label_text("Email", cx)))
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
                                .child("Your email is your sign-in identity and cannot be changed here."),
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
                        button("prof-save", "Save changes", BtnKind::Primary, false, cx).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.settings_save_profile(cx)),
                        )
                    })),
            )
            .child(section_head("Delete account", None, cx))
            .child(card(
                vec![
                    setting_row(
                        "Delete your account",
                        Some("Removes you from every workspace. This cannot be undone."),
                        button("prof-delete", "Delete account…", BtnKind::Danger, false, cx)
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
        self.render_settings_frame("Profile", true, body.into_any_element(), cx)
    }
}
