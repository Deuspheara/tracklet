//! Invite-teammates dialog and the send/answer flow.
//!
//! Owns: `open_invite`, `invite_dialog`, `settings_send_invites`, `settings_invites_done`.
//! Entry points: `open_invite`.
//! Depends on: `api_client`, `dialogs`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Open invite.
    pub fn open_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings
            .invite
            .input
            .update(cx, |i, cx| i.set_text("", cx));
        self.settings.error = None;
        self.settings.dialog = Some(Dialog::Invite { role: ROLE_MEMBER });
        focus_input(&self.settings.invite.input.clone(), window, cx);
        cx.notify();
    }

    /// Invite dialog.
    pub(crate) fn render_invite_dialog(&mut self, role: i64, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let err = self.settings.error.clone();
        let mark = div()
            .size(px(16.))
            .rounded(px(4.))
            .bg(t.colors.accent)
            .flex()
            .items_center()
            .justify_center()
            .child(icon("check", 11., t.colors.accent_fg));
        let seg = segmented_bar("seg-invite-role", cx).children(
            [ROLE_MEMBER, ROLE_ADMIN, ROLE_GUEST].map(|r| {
                segment(("invite-role", r as usize), role_label(r), role == r, cx).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.settings.dialog = Some(Dialog::Invite { role: r });
                        cx.notify();
                    }),
                )
            }),
        );
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(mark)
            .child(i18n::t(i18n::MAC_SETTINGS_INVITE_TO_YOUR_WORKSPACE));
        let close = self.render_dialog_close_button(cx);
        let card = ui::dialog_card_titled(
            560.,
            i18n::t(i18n::MAC_SETTINGS_INVITE_TO_YOUR_WORKSPACE),
            title,
            close,
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(i18n::t(i18n::MAC_SETTINGS_EMAIL)),
                )
                .child(text_field(
                    "invite-email",
                    self.settings.invite.focused,
                    &self.settings.invite.input,
                    None,
                    None,
                    FieldState {
                        error: err.is_some(),
                        disabled: false,
                    },
                    Some(52.),
                    cx,
                ))
                .children(err.map(|e| field_error(e, cx)))
                .child(self.render_dialog_footer(
                    Some(seg.into_any_element()),
                    i18n::t(i18n::MAC_SETTINGS_SEND_INVITES),
                    BtnKind::Primary,
                    false,
                    cx,
                )),
        );
        card.into_any_element()
    }

    /// Settings send invites.
    pub(crate) fn settings_send_invites(&mut self, role: i64, cx: &mut Context<Self>) {
        let raw = self.settings.invite.input.read(cx).text().to_string();
        let emails: Vec<String> = raw
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if emails.is_empty() {
            self.settings.error =
                Some(i18n::t(i18n::MAC_SETTINGS_ENTER_AT_LEAST_ONE_EMAIL_ADDRESS).into());
            cx.notify();
            return;
        }
        if let Some(bad) = emails
            .iter()
            .find(|e| !e.contains('@') || e.starts_with('@') || e.ends_with('@'))
        {
            self.settings.error = Some(i18n::fill(
                i18n::t(i18n::MAC_SETTINGS_BAD_EMAIL),
                "email",
                bad,
            ));
            cx.notify();
            return;
        }
        self.settings.busy = true;
        self.settings.error = None;
        let api = self.settings_api();
        let futs: Vec<_> = emails.iter().map(|e| api.invite(e.clone(), role)).collect();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = futures::future::join_all(futs).await;
            let _ = this.update(cx, |t, cx| t.settings_invites_done(res, cx));
        })
        .detach();
    }

    fn settings_invites_done(&mut self, res: Vec<Result<(), String>>, cx: &mut Context<Self>) {
        self.settings.busy = false;
        let mut ok = 0;
        let mut first_err = None;
        for r in res {
            match r {
                Ok(()) => ok += 1,
                Err(m) => first_err = first_err.or(Some(m)),
            }
        }
        if ok > 0 {
            self.load_invitations(cx);
        }
        match first_err {
            Some(m) => {
                self.settings.error = Some(if ok > 0 {
                    i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_SETTINGS_SOME_FAILED), "count", ok),
                        "error",
                        m,
                    )
                } else {
                    m
                });
            }
            None => {
                self.settings.dialog = None;
                self.settings_toast(i18n::counted(
                    ok as usize,
                    i18n::MAC_SETTINGS_INVITATIONS_SENT_ONE,
                    i18n::MAC_SETTINGS_INVITATIONS_SENT_OTHER,
                ));
            }
        }
        cx.notify();
    }
}
