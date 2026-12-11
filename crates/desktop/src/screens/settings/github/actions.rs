//! What the GitHub page does: load, connect, a new secret, disconnect and the team rules, and
//! for the GitHub App: connect in the browser, sync now and disconnect. The server holds all of
//! it, so only the team switches are shown before it answers.
//!
//! Owns: `Tracklet::{load_github, create_github_secret, disconnect_github, set_github_team,
//! load_github_app, connect_github_app, sync_github_app, disconnect_github_app}`.
//! Entry points: `settings_load_remote` (page entry) and the page's controls.
//! Depends on: `services::api_github`.
use super::super::*;
use crate::i18n;
use crate::services::api_github::{GithubTeam, GithubWebhook, RuleSlot};
use std::time::Duration;

const PAGE: SettingsPage = SettingsPage::Github;
/// Syncs happen on their own: how often the app's connections are looked at again.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

impl Tracklet {
    /// The client of the integration's endpoints.
    fn github_api(&self) -> ApiClient {
        #[cfg(test)]
        if let Some(api) = &self.settings.github.api {
            return api.clone();
        }
        self.settings_api()
    }

    /// Fetch the connection, its latest deliveries and the team rules.
    pub(crate) fn load_github(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled || self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        let seq = self.settings.github.status.begin();
        let fut = self.github_api().github_status();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.github.status.finish(seq, res.map(|s| vec![s]));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Connect (`replace` false) or issue a new secret, then show it once.
    pub(crate) fn create_github_secret(&mut self, replace: bool, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        self.settings.busy = true;
        self.settings.error = None;
        let fut = self.github_api().github_webhook(replace);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| t.github_secret_created(res, cx));
        })
        .detach();
        cx.notify();
    }

    fn github_secret_created(
        &mut self,
        res: Result<GithubWebhook, String>,
        cx: &mut Context<Self>,
    ) {
        self.settings.busy = false;
        let here = self.view == View::Settings(SettingsPage::Github);
        match res {
            // The secret cannot be asked for again, so it is shown wherever the dialog was.
            Ok(webhook) if here => {
                self.settings.menu = None;
                self.settings.dialog = Some(Dialog::GithubSecret(webhook));
                self.load_github(cx);
            }
            Ok(_) => self.settings_toast(i18n::t(
                i18n::MAC_INTEGRATIONS_GITHUB_SECRET_CREATED_OPEN_SETTINGS_GITHUB,
            )),
            Err(e) if self.settings.dialog.is_some() => self.settings.error = Some(e),
            Err(e) => {
                self.settings_toast(e);
                self.load_github(cx);
            }
        }
        cx.notify();
    }

    /// Remove the webhook and its rules (confirmed in a dialog).
    pub(crate) fn disconnect_github(&mut self, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        self.settings.busy = true;
        self.settings.error = None;
        let fut = self.github_api().github_disconnect();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.busy = false;
                match res {
                    Ok(()) => {
                        t.close_settings_dialog(cx);
                        t.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_GITHUB_DISCONNECTED));
                        t.load_github(cx);
                    }
                    Err(e) if t.settings.dialog.is_some() => t.settings.error = Some(e),
                    Err(e) => t.settings_toast(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Turn a team on or off, or change one of its moves.
    pub(crate) fn set_github_team(
        &mut self,
        team: Uuid,
        enabled: bool,
        change: Option<(RuleSlot, Option<Uuid>)>,
        cx: &mut Context<Self>,
    ) {
        let apply = |t: &mut GithubTeam| {
            if t.id == team {
                t.enabled = enabled;
                if let Some((slot, state)) = change {
                    t.moves[slot as usize] = state;
                }
            }
        };
        self.settings.github.status.edit(|items| {
            items.iter_mut().flat_map(|s| &mut s.teams).for_each(apply);
        });
        self.settings.github.app.edit(|items| {
            items.iter_mut().flat_map(|a| &mut a.teams).for_each(apply);
        });
        cx.notify();
        if !self.settings.remote_enabled {
            return;
        }
        let fut = self.github_api().github_set_team(team, enabled, change);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                if let Err(e) = res {
                    t.settings_toast(i18n::fill(
                        i18n::t(i18n::MAC_INTEGRATIONS_NOT_SAVED),
                        "error",
                        e,
                    ));
                }
                // The server's rule is the truth (it picks a new team's statuses).
                t.load_github(cx);
                t.refresh_github_app(cx);
            });
        })
        .detach();
    }

    /// Fetch the app's connections and keep them current while the page is shown.
    pub(crate) fn load_github_app(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled || self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        self.settings.github.visit += 1;
        self.refresh_github_app(cx);
        let visit = self.settings.github.visit;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let more = this.update(cx, |t, cx| {
                    let here = t.view == View::Settings(PAGE) && t.settings.github.visit == visit;
                    let connected = t
                        .settings
                        .github
                        .current_app()
                        .is_some_and(|a| !a.connections.is_empty());
                    if here && connected {
                        t.refresh_github_app(cx);
                    }
                    here
                });
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    pub(crate) fn refresh_github_app(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let seq = self.settings.github.app.begin();
        let fut = self.github_api().github_app();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.github.app.finish(seq, res.map(|a| vec![a]));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The web app's GitHub page: GitHub sends the person back there, signed in to it.
    pub(crate) fn github_web_address(&self) -> String {
        self.web_settings_address("github")
    }

    /// Connecting happens in the browser.
    pub(crate) fn connect_github_app(&mut self, cx: &mut Context<Self>) {
        let address = self.github_web_address();
        cx.open_url(&address);
        self.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_CONTINUE_IN_YOUR_BROWSER));
        cx.notify();
    }

    /// Read a connection again now.
    pub(crate) fn sync_github_app(&mut self, connection: Uuid, cx: &mut Context<Self>) {
        if !self.settings.github.pending.insert(connection) {
            return;
        }
        let fut = self.github_api().github_app_sync(connection);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.github.pending.remove(&connection);
                match res {
                    Ok(()) => t.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_SYNC_ASKED_FOR)),
                    Err(e) => t.settings_toast(e),
                }
                t.refresh_github_app(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Remove the app from an account (confirmed in a dialog).
    pub(crate) fn disconnect_github_app(&mut self, connection: Uuid, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        self.settings.busy = true;
        self.settings.error = None;
        let fut = self.github_api().github_app_disconnect(connection);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.busy = false;
                match res {
                    Ok(()) => {
                        t.close_settings_dialog(cx);
                        t.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_ACCOUNT_DISCONNECTED));
                        t.refresh_github_app(cx);
                    }
                    Err(e) if t.settings.dialog.is_some() => t.settings.error = Some(e),
                    Err(e) => t.settings_toast(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
