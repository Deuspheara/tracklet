//! Settings overlay: modal frame, dialog dispatch, shared footer/close button and the confirm dialog.
//!
//! Owns: `settings_overlay`, `settings_dialog`, `dialog_footer`, `confirm_dialog`.
//! Entry points: `settings_overlay` (called from the root render).
//! Depends on: `state`, per-page dialogs.
use super::*;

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
            Dialog::AgentLimit(key) => self.render_agent_limit_dialog(key, cx),
            Dialog::Confirm(c) => self.confirm_dialog(c, cx),
        }
    }

    /// Dialog close button.
    pub(crate) fn render_dialog_close_button(&self, cx: &mut Context<Self>) -> AnyElement {
        ui::icon_btn("dialog-x", "x", cx)
            .accessibility_label("Close")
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
                button("dlg-cancel", "Cancel", BtnKind::Secondary, false, cx).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings_dialog(cx)),
                ),
            )
            .child(
                button(
                    "dlg-ok",
                    if busy { "Working…" } else { primary },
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
                "Remove member",
                format!(
                    "{} will lose access to this workspace. Their issues and comments stay.",
                    l.user_name(*u)
                ),
                "Remove",
                false,
            ),
            Confirm::RevokeInvite { email, .. } => (
                "Revoke invitation",
                format!("{email} can no longer use this invitation. You can invite them again."),
                "Revoke",
                false,
            ),
            Confirm::InviteLink { email, .. } => {
                kind = BtnKind::Primary;
                (
                    "Copy invite link",
                    format!(
                        "This creates a new link for {email}, valid for 7 days, and copies it. The code in the earlier email stops working."
                    ),
                    "Copy link",
                    false,
                )
            }
            Confirm::DeleteLabel(id) => {
                let n = self.count_label_usage(*id).0;
                (
                    "Delete label",
                    format!(
                        "Delete \u{201c}{}\u{201d}? It is removed from {n} issue{}.",
                        l.labels.get(id).map_or("", |x| x.name.as_str()),
                        if n == 1 { "" } else { "s" }
                    ),
                    "Delete",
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
                    "Delete status",
                    if only {
                        "A team needs at least one status.".to_string()
                    } else if n > 0 {
                        format!(
                            "{n} issue{} use this status. Move them to another status first.",
                            if n == 1 { "" } else { "s" }
                        )
                    } else {
                        "No issues use this status. Delete it?".to_string()
                    },
                    "Delete",
                    only || n > 0,
                )
            }
            Confirm::RotateGithubSecret => (
                "New webhook secret",
                "GitHub\u{2019}s deliveries are refused until you paste the new secret into the webhook there.".to_string(),
                "Create secret",
                false,
            ),
            Confirm::DisconnectGithub => (
                "Disconnect GitHub",
                "The webhook address stops working and the team rules are removed. Links already on issues stay. Delete the webhook in GitHub too.".to_string(),
                "Disconnect",
                false,
            ),
            Confirm::DisconnectGithubApp { account, .. } => (
                "Disconnect account",
                format!(
                    "The app is removed from {account} on GitHub. Links already on issues stay."
                ),
                "Disconnect",
                false,
            ),
            Confirm::DisconnectConnection { account, name, .. } => (
                "Disconnect account",
                format!(
                    "Tracklet\u{2019}s access to {account} on {name} is removed. Links already on issues stay."
                ),
                "Disconnect",
                false,
            ),
            Confirm::RotateWebhookSecret(_) => (
                "New signing secret",
                "What is sent from now on is signed with the new secret: give it to the receiver.".to_string(),
                "Create secret",
                false,
            ),
            Confirm::DeleteWebhook(id) => {
                let url = self.settings.webhooks.hook(*id).map_or("this address", |h| &h.url);
                (
                    "Delete webhook",
                    format!("Nothing more is sent to {url}, including what is waiting."),
                    "Delete",
                    false,
                )
            }
            Confirm::DisconnectApp { name, .. } => (
                "Disconnect app",
                format!(
                    "\u{201c}{name}\u{201d} stops at once: its access ends and its webhooks are \
                     removed. To use it again, connect it from the app."
                ),
                "Disconnect",
                false,
            ),
            Confirm::DeleteAccount => (
                "Delete account",
                "Your account, name and email are removed, and you are signed out everywhere. Issues, comments and documents others read stay, under a deleted-account name. A workspace where you are the only member is deleted with you; one where you are the only owner needs a new owner first.\n\nThis cannot be undone. You finish in your browser, with a code we email you."
                    .to_string(),
                "Continue in browser",
                false,
            ),
            Confirm::RevokeToken { name, agent, .. } => (
                "Revoke token",
                format!(
                    "\u{201c}{name}\u{201d} stops working immediately, including connections that are open now. This cannot be undone.{}",
                    if *agent {
                        " The agent stays a member of the workspace."
                    } else {
                        ""
                    }
                ),
                "Revoke",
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
