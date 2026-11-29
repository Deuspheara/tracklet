//! Server-held settings lists (pending invitations, API tokens): loading state and the actions on
//! them. These are not synced entities, so the server answer is the truth: nothing is optimistic.
//!
//! Owns: `Remote`, `settings_load_remote`, revoke / new-link actions, accepting an invite link.
//! Entry points: `settings_load_remote` (page entry), `run_remote_confirm` (confirm dialog).
//! Depends on: `services::api_admin`.
use super::*;
use crate::services::api_admin::{ApiTokenInfo, PendingInvite};

/// A list fetched from the server. `items` stays while a refresh is in flight.
#[derive(Clone, Debug)]
pub struct Remote<T> {
    pub items: Vec<T>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    /// Only the answer to the latest request is applied.
    seq: u64,
}

impl<T> Default for Remote<T> {
    fn default() -> Self {
        Remote {
            items: vec![],
            loaded: false,
            loading: false,
            error: None,
            seq: 0,
        }
    }
}

impl<T> Remote<T> {
    /// Mark a request as started and return its ticket.
    pub fn begin(&mut self) -> u64 {
        self.seq += 1;
        self.loading = true;
        self.error = None;
        self.seq
    }

    /// Apply the answer of request `seq` (stale answers are dropped).
    pub fn finish(&mut self, seq: u64, res: Result<Vec<T>, String>) {
        if seq != self.seq {
            return;
        }
        self.loading = false;
        match res {
            Ok(items) => {
                self.items = items;
                self.loaded = true;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Change rows ahead of the server (it is asked again afterwards), dropping answers
    /// requested before.
    pub fn edit(&mut self, change: impl FnOnce(&mut [T])) {
        change(&mut self.items);
        self.seq += 1;
        self.loading = false;
    }

    /// Remove rows locally once the server confirmed it, and drop answers requested before that.
    pub fn remove(&mut self, gone: impl Fn(&T) -> bool) {
        self.items.retain(|i| !gone(i));
        self.seq += 1;
        self.loading = false;
    }
}

impl Tracklet {
    /// Fetch what `page` lists from the server (called on every visit).
    pub(crate) fn settings_load_remote(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        match page {
            SettingsPage::Members if self.settings_my_role() >= ROLE_ADMIN => {
                self.load_invitations(cx)
            }
            SettingsPage::Tokens => self.load_tokens(cx),
            SettingsPage::Github => {
                self.load_github(cx);
                self.load_github_app(cx);
            }
            SettingsPage::AgentActions => self.load_agent_actions(cx),
            SettingsPage::Webhooks => self.load_webhooks(cx),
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
                        self.settings_toast("Invitation revoked");
                    }
                    Confirm::InviteLink { .. } => {
                        if let Some(link) = link {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
                            self.settings_toast(
                                "New invite link copied. The earlier code no longer works.",
                            );
                        }
                        self.load_invitations(cx);
                    }
                    Confirm::RevokeToken { id, .. } => {
                        self.settings.tokens.remove(|t| t.id == *id);
                        self.settings_toast("Token revoked");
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
                            .child(format!("Could not load {what}: {e}")),
                    )
                    .child(
                        button("remote-retry", "Retry", BtnKind::Secondary, false, cx).on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.settings_load_remote(page, cx);
                                cx.notify();
                            }),
                        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_answer_applies_and_removal_beats_stale_ones() {
        let mut r: Remote<i32> = Remote::default();
        let first = r.begin();
        let second = r.begin();
        r.finish(first, Ok(vec![1]));
        assert!(r.loading && !r.loaded);
        r.finish(second, Ok(vec![1, 2]));
        assert_eq!(r.items, [1, 2]);
        let stale = r.begin();
        r.remove(|i| *i == 1);
        r.finish(stale, Ok(vec![1, 2]));
        assert_eq!(r.items, [2], "a revoked row does not come back");
        let failed = r.begin();
        r.finish(failed, Err("offline".into()));
        assert_eq!(r.items, [2]);
        assert_eq!(r.error.as_deref(), Some("offline"));
    }
}
