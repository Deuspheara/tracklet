//! Settings overlay: modal frame, dialog dispatch, shared footer/close button and the confirm dialog.
//!
//! Owns: `settings_overlay`, `settings_dialog`, `dialog_footer`, `confirm_dialog`.
//! Entry points: `settings_overlay` (called from the root render).
//! Depends on: `state`, per-page dialogs.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Settings overlay.
    pub(crate) fn render_settings_overlay(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !matches!(self.view, View::Settings(_)) {
            return None;
        }
        let live = self.settings.dialog.clone().map(Some);
        shared::presence::remember("settings-dlg", live.as_ref());
        if live.is_none()
            && let Some(el) = self.render_ghost(
                "settings-dlg",
                ui::motion::EXIT_BASE,
                cx,
                |this, d: Option<Dialog>| this.settings.dialog = d,
                |this| this.settings.dialog.take(),
                |this, cx| this.render_settings_dialog_layer(cx),
            )
        {
            return Some(el);
        }
        self.render_settings_dialog_layer(cx)
    }

    /// The dialog card over its scrim (`exit_fade` makes it fade out while a ghost renders).
    fn render_settings_dialog_layer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx);
        if let Some(d) = self.settings.dialog.clone() {
            let card = self.render_settings_dialog(d, cx);
            return Some(shared::presence::exit_fade(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(
                        div()
                            .id("settings-scrim")
                            .silent()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .bg(t.colors.overlay)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.close_settings_dialog(cx)
                            })),
                    )
                    .child(shared::modal::dialog_slot(card, cx))
                    .key_context("SettingsDialog")
                    .on_action(cx.listener(|this, _: &CloseSettingsDialog, _, cx| {
                        this.close_settings_dialog(cx)
                    })),
                "settings-dlg-exit",
            ));
        }
        None
    }

    fn render_settings_dialog(&mut self, d: Dialog, cx: &mut Context<Self>) -> AnyElement {
        match d {
            Dialog::Invite { role } => self.render_invite_dialog(role, cx),
            Dialog::Label { id, color } => self.render_label_dialog(id, color, cx),
            Dialog::Merge { from, to } => self.render_merge_dialog(from, to, cx),
            Dialog::State {
                team,
                id,
                kind,
                color,
            } => self.render_state_dialog(team, id, kind, color, cx),
            Dialog::Team { parent, inherits } => self.render_team_dialog(parent, inherits, cx),
            Dialog::Recurrence { team, id, cadence } => {
                self.render_recurrence_dialog(team, id, cadence, cx)
            }
            Dialog::Token { agent, scopes } => self.render_token_dialog(agent, scopes, cx),
            Dialog::Secret { name, token } => self.render_secret_dialog(name, token, cx),
            Dialog::RenameAgent { agent } => self.render_agent_rename_dialog(agent, cx),
            Dialog::GithubSecret(webhook) => self.render_github_secret_dialog(webhook, cx),
            Dialog::Webhook { id, events } => self.render_webhook_dialog(id, events, cx),
            Dialog::WebhookSecret(secret) => self.render_webhook_secret_dialog(secret, cx),
            Dialog::Jira => self.render_jira_dialog(cx),
            Dialog::AgentLimit(key) => self.render_agent_limit_dialog(key, cx),
            Dialog::Confirm(c) => self.confirm_dialog(c, cx),
        }
    }

    /// Dialog close button.
    pub(crate) fn render_dialog_close_button(&self, cx: &mut Context<Self>) -> AnyElement {
        ui::icon_btn("dialog-x", "x", cx)
            .accessibility_label(i18n::t(i18n::MAC_SETTINGS_CLOSE))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings_dialog(cx)))
            .into_any_element()
    }

    /// Footer row of a dialog: optional left slot, Cancel + primary on the right.
    pub(crate) fn render_dialog_footer(
        &self,
        left: Option<AnyElement>,
        primary: &'static str,
        kind: BtnKind,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let busy = self.settings.busy;
        div()
            .mt(px(16.))
            .flex()
            .items_center()
            .gap(px(8.))
            .children(left)
            .child(div().flex_1())
            .child(
                button(
                    "dlg-cancel",
                    i18n::t(i18n::MAC_SETTINGS_CANCEL),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings_dialog(cx)),
                ),
            )
            .child(
                button(
                    "dlg-ok",
                    if busy {
                        i18n::t(i18n::MAC_SETTINGS_WORKING)
                    } else {
                        primary
                    },
                    kind,
                    disabled || busy,
                    cx,
                )
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe("dlg-ok".to_string()))
                })
                .on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.submit_settings_dialog(cx)),
                ),
            )
    }

    /// Confirm dialog.
    pub(crate) fn confirm_dialog(&mut self, c: Confirm, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let mut kind = BtnKind::Danger;
        let (title, body, action, blocked) = match &c {
            Confirm::RemoveMember(u) => (
                i18n::t(i18n::MAC_SETTINGS_REMOVE_MEMBER),
                i18n::fill(
                    i18n::t(i18n::MAC_SETTINGS_REMOVE_MEMBER_BODY),
                    "name",
                    l.user_name(*u),
                ),
                i18n::t(i18n::MAC_SETTINGS_REMOVE),
                false,
            ),
            Confirm::RevokeInvite { email, .. } => (
                i18n::t(i18n::MAC_SETTINGS_REVOKE_INVITATION),
                i18n::fill(
                    i18n::t(i18n::MAC_SETTINGS_REVOKE_INVITE_BODY),
                    "email",
                    email,
                ),
                i18n::t(i18n::MAC_SETTINGS_REVOKE),
                false,
            ),
            Confirm::InviteLink { email, .. } => {
                kind = BtnKind::Primary;
                (
                    i18n::t(i18n::MAC_SETTINGS_COPY_INVITE_LINK),
                    i18n::fill(i18n::t(i18n::MAC_SETTINGS_INVITE_LINK_BODY), "email", email),
                    i18n::t(i18n::MAC_SETTINGS_COPY_LINK),
                    false,
                )
            }
            Confirm::DeleteLabel(id) => {
                let n = self.count_label_usage(*id).0;
                (
                    i18n::t(i18n::MAC_SETTINGS_DELETE_LABEL),
                    i18n::fill(
                        &i18n::fill(
                            i18n::t(if n == 1 {
                                i18n::MAC_SETTINGS_DELETE_LABEL_ONE
                            } else {
                                i18n::MAC_SETTINGS_DELETE_LABEL_MANY
                            }),
                            "count",
                            n,
                        ),
                        "name",
                        l.labels.get(id).map_or("", |x| x.name.as_str()),
                    ),
                    i18n::t(i18n::MAC_SETTINGS_DELETE),
                    false,
                )
            }
            Confirm::DeleteState(s) => {
                let n = self.count_state_usage(*s);
                let only = l
                    .states
                    .get(s)
                    .and_then(|x| l.states_by_team.get(&x.team))
                    .is_some_and(|v| v.len() <= 1);
                (
                    i18n::t(i18n::MAC_SETTINGS_DELETE_STATUS),
                    if only {
                        i18n::t(i18n::MAC_SETTINGS_A_TEAM_NEEDS_AT_LEAST_ONE).to_string()
                    } else if n > 0 {
                        i18n::fill(
                            i18n::t(if n == 1 {
                                i18n::MAC_SETTINGS_STATUS_USED_ONE
                            } else {
                                i18n::MAC_SETTINGS_STATUS_USED_MANY
                            }),
                            "count",
                            n,
                        )
                    } else {
                        i18n::t(i18n::MAC_SETTINGS_NO_ISSUES_USE_THIS_STATUS_DELETE).to_string()
                    },
                    i18n::t(i18n::MAC_SETTINGS_DELETE),
                    only || n > 0,
                )
            }
            Confirm::RotateGithubSecret => (
                i18n::t(i18n::MAC_SETTINGS_NEW_WEBHOOK_SECRET),
                i18n::t(i18n::MAC_SETTINGS_GITHUB_SDELIVERIES_ARE_REFUSED_UNTIL).to_string(),
                i18n::t(i18n::MAC_SETTINGS_CREATE_SECRET),
                false,
            ),
            Confirm::DisconnectGithub => (
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT_GITHUB),
                i18n::t(i18n::MAC_SETTINGS_THE_WEBHOOK_ADDRESS_STOPS_WORKING_AND).to_string(),
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT),
                false,
            ),
            Confirm::DisconnectGithubApp { account, .. } => (
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT_ACCOUNT),
                i18n::fill(i18n::t(i18n::MAC_SETTINGS_APP_REMOVED), "account", account),
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT),
                false,
            ),
            Confirm::DisconnectConnection { account, name, .. } => (
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT_ACCOUNT),
                i18n::fill(
                    &i18n::fill(
                        i18n::t(i18n::MAC_SETTINGS_ACCESS_REMOVED),
                        "account",
                        account,
                    ),
                    "name",
                    name,
                ),
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT),
                false,
            ),
            Confirm::RotateWebhookSecret(_) => (
                i18n::t(i18n::MAC_SETTINGS_NEW_SIGNING_SECRET),
                i18n::t(i18n::MAC_SETTINGS_WHAT_IS_SENT_FROM_NOW_ON).to_string(),
                i18n::t(i18n::MAC_SETTINGS_CREATE_SECRET),
                false,
            ),
            Confirm::DeleteWebhook(id) => {
                let url = self
                    .settings
                    .webhooks
                    .hook(*id)
                    .map_or(i18n::t(i18n::MAC_SETTINGS_THIS_ADDRESS), |h| &h.url);
                (
                    i18n::t(i18n::MAC_SETTINGS_DELETE_WEBHOOK),
                    i18n::fill(i18n::t(i18n::MAC_SETTINGS_WEBHOOK_GONE), "url", url),
                    i18n::t(i18n::MAC_SETTINGS_DELETE),
                    false,
                )
            }
            Confirm::DisconnectApp { name, .. } => (
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT_APP),
                i18n::fill(i18n::t(i18n::MAC_SETTINGS_APP_STOPS), "name", name),
                i18n::t(i18n::MAC_SETTINGS_DISCONNECT),
                false,
            ),
            Confirm::DeleteAccount => (
                i18n::t(i18n::MAC_SETTINGS_DELETE_ACCOUNT),
                i18n::t(i18n::MAC_SETTINGS_DELETE_ACCOUNT_BODY).to_string(),
                i18n::t(i18n::MAC_SETTINGS_CONTINUE_IN_BROWSER),
                false,
            ),
            Confirm::RevokeToken { name, agent, .. } => (
                i18n::t(i18n::MAC_SETTINGS_REVOKE_TOKEN),
                {
                    let mut body =
                        i18n::fill(i18n::t(i18n::MAC_SETTINGS_TOKEN_STOPS), "name", name);
                    if *agent {
                        body.push(' ');
                        body.push_str(i18n::t(i18n::MAC_SETTINGS_AGENT_STAYS));
                    }
                    body
                },
                i18n::t(i18n::MAC_SETTINGS_REVOKE),
                false,
            ),
        };
        let error = self.settings.error.clone();
        let close = self.render_dialog_close_button(cx);
        let card = ui::alert_card(440., title, body.clone(), close, cx).child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .text_size(t.text.body)
                        .text_color(t.colors.text_secondary)
                        .line_height(px(20.))
                        .child(body),
                )
                .children(error.map(|e| field_error(e, cx)))
                .child(self.render_dialog_footer(None, action, kind, blocked, cx)),
        );
        card.into_any_element()
    }
}
