//! Server-held settings lists (pending invitations, API tokens, connected apps): loading state and the actions on
//! them. These are not synced entities, so the server answer is the truth: nothing is optimistic.
//!
//! Owns: `settings_load_remote`, revoke / new-link actions, accepting an invite link.
//! Entry points: `settings_load_remote` (page entry), `run_remote_confirm` (confirm dialog).
//! Depends on: `services::api_admin`, `shared::remote`.
use super::*;
use crate::i18n;
use crate::services::api_admin::{ApiTokenInfo, PendingInvite};

impl Tracklet {
    /// Fetch what `page` lists from the server (called on every visit).
    pub(crate) fn settings_load_remote(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        match page {
            SettingsPage::Members if self.settings_my_role() >= ROLE_ADMIN => {
                self.load_invitations(cx)
            }
            SettingsPage::Tokens => self.load_tokens(cx),
            SettingsPage::Workspace if self.settings_my_role() >= ROLE_ADMIN => {
                self.load_jira_runs(cx)
            }
            SettingsPage::Connections => {
                if self.settings_my_role() >= ROLE_ADMIN {
                    self.load_connectors(cx);
                    self.load_github(cx);
                    self.load_webhooks(cx);
                }
                self.load_connected_apps(cx);
            }
            SettingsPage::Github => {
                self.load_github(cx);
                self.load_github_app(cx);
            }
            SettingsPage::AgentActions => self.load_agent_actions(cx),
            SettingsPage::Webhooks => self.load_webhooks(cx),
            SettingsPage::ConnectedApps => self.load_connected_apps(cx),
            SettingsPage::Subscription => self.load_billing(cx),
            SettingsPage::Notifications => self.load_slack(cx),
            _ => {}
        }
    }

    pub(crate) fn load_invitations(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let seq = self.settings.invites.begin();
        let fut = self.settings_api().invitations();
        cx.spawn(async move |this, cx| {
            let res: Result<Vec<PendingInvite>, String> = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.invites.finish(seq, res);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn load_tokens(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let seq = self.settings.tokens.begin();
        let fut = self.settings_api().tokens();
        cx.spawn(async move |this, cx| {
            let res: Result<Vec<ApiTokenInfo>, String> = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.tokens.finish(seq, res);
                cx.notify();
            });
        })
        .detach();
    }

    /// Run the server action behind a confirm dialog. The dialog shows progress and stays open with
    /// the error when it fails.
    pub(crate) fn run_remote_confirm(&mut self, c: Confirm, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        let api = self.settings_api();
        let fut = match &c {
            Confirm::RevokeInvite { id, .. } => {
                let f = api.revoke_invitation(*id);
                futures::future::FutureExt::boxed(async move { f.await.map(|_| None) })
            }
            Confirm::InviteLink { id, .. } => {
                let f = api.invitation_link(*id);
                futures::future::FutureExt::boxed(async move { f.await.map(Some) })
            }
            Confirm::RevokeToken { id, .. } => {
                let f = api.revoke_token(*id);
                futures::future::FutureExt::boxed(async move { f.await.map(|_| None) })
            }
            Confirm::DisconnectApp { id, .. } => {
                let f = api.disconnect_app(*id);
                futures::future::FutureExt::boxed(async move { f.await.map(|_| None) })
            }
            _ => return,
        };
        self.settings.busy = true;
        self.settings.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| t.remote_confirm_done(c, res, cx));
        })
        .detach();
    }

    /// Apply the server's answer to a confirmed action.
    pub(crate) fn remote_confirm_done(
        &mut self,
        c: Confirm,
        res: Result<Option<String>, String>,
        cx: &mut Context<Self>,
    ) {
        // The user may have closed the dialog (or opened another) meanwhile.
        let showing = self.settings.dialog == Some(Dialog::Confirm(c.clone()));
        if showing {
            self.settings.busy = false;
        }
        match res {
            Ok(link) => {
                match &c {
                    Confirm::RevokeInvite { id, .. } => {
                        self.settings.invites.remove(|i| i.id == *id);
                        self.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_INVITATION_REVOKED));
                    }
                    Confirm::InviteLink { .. } => {
                        if let Some(link) = link {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
                            self.settings_toast(i18n::t(
                                i18n::MAC_INTEGRATIONS_NEW_INVITE_LINK_COPIED_THE_EARLIER,
                            ));
                        }
                        self.load_invitations(cx);
                    }
                    Confirm::RevokeToken { id, .. } => {
                        self.settings.tokens.remove(|t| t.id == *id);
                        self.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_TOKEN_REVOKED));
                    }
                    Confirm::DisconnectApp { id, .. } => {
                        self.settings.connected_apps.remove(|a| a.id == *id);
                        self.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_APP_DISCONNECTED));
                    }
                    _ => {}
                }
                if showing {
                    self.close_settings_dialog(cx);
                }
            }
            Err(e) if showing => self.settings.error = Some(e),
            Err(e) => self.settings_toast(e),
        }
        cx.notify();
    }

    /// Loading placeholders, or the error with a retry button, under a server list. `None` when the
    /// rows can speak for themselves.
    pub(crate) fn render_remote_status<T>(
        &self,
        list: &Remote<T>,
        what: &'static str,
        page: SettingsPage,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let t = theme(cx);
        if let Some(e) = &list.error {
            return Some(
                div()
                    .mt(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .text_size(t.text.small)
                    .child(
                        div()
                            .min_w_0()
                            .text_color(t.colors.danger)
                            .child(i18n::fill(
                                &i18n::fill(
                                    i18n::t(i18n::MAC_INTEGRATIONS_COULD_NOT_LOAD),
                                    "what",
                                    what,
                                ),
                                "error",
                                e,
                            )),
                    )
                    .child(
                        button(
                            "remote-retry",
                            i18n::t(i18n::MAC_INTEGRATIONS_RETRY),
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.settings_load_remote(page, cx);
                                cx.notify();
                            },
                        )),
                    )
                    .into_any_element(),
            );
        }
        (list.loading && !list.loaded).then(|| {
            let radius = t.radii.md;
            div()
                .mt(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                // Keys past those of any list placeholder.
                .child(skeleton(usize::MAX - 1, None, 28., radius, cx))
                .child(skeleton(usize::MAX, None, 28., radius, cx))
                .into_any_element()
        })
    }
}
