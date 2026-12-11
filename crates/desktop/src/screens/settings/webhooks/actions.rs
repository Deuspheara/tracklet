//! What the webhooks page does: load, add and edit through the dialog, turn off and on, test, a
//! new secret and removal. The server holds all of it, so only the switch shows before it
//! answers.
//!
//! Owns: `Tracklet::{load_webhooks, open_webhook_dialog, submit_webhook_dialog,
//! set_webhook_enabled, test_webhook, replace_webhook_secret, remove_webhook}`.
//! Entry points: `settings_load_remote` (page entry) and the page's controls.
//! Depends on: `services::api_webhooks`.
use super::super::*;
use crate::i18n;
use crate::services::api_webhooks::WebhookSecret;
use std::future::Future;

const TITLE: SettingsPage = SettingsPage::Webhooks;

impl Tracklet {
    /// The client of the webhook endpoints.
    fn webhooks_api(&self) -> ApiClient {
        #[cfg(test)]
        if let Some(api) = &self.settings.webhooks.api {
            return api.clone();
        }
        self.settings_api()
    }

    /// Fetch the webhooks and how their deliveries go.
    pub(crate) fn load_webhooks(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled || self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        let seq = self.settings.webhooks.list.begin();
        let fut = self.webhooks_api().webhooks();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.webhooks.list.finish(seq, res.map(|l| vec![l]));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The dialog for a new webhook (`None`) or an existing one.
    pub(crate) fn open_webhook_dialog(
        &mut self,
        id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hook = id.and_then(|id| self.settings.webhooks.hook(id).cloned());
        let url = hook.as_ref().map_or(String::new(), |h| h.url.clone());
        let events = hook.as_ref().map_or([true; 3], |h| h.events);
        self.settings.error = None;
        self.settings.busy = false;
        self.settings.menu = None;
        self.settings.dialog = Some(Dialog::Webhook { id, events });
        let field = self.settings.webhook_url.input.clone();
        field.update(cx, |i, cx| {
            i.set_text(&url, cx);
            i.focus(window, cx);
        });
        cx.notify();
    }

    /// Save the dialog: add the webhook (then show its secret) or change it.
    pub(crate) fn submit_webhook_dialog(
        &mut self,
        id: Option<Uuid>,
        events: [bool; 3],
        cx: &mut Context<Self>,
    ) {
        if self.settings.busy {
            return;
        }
        let input = &self.settings.webhook_url.input;
        let url = input.read(cx).text().trim().to_string();
        let problem = if url.is_empty() {
            Some(i18n::t(i18n::MAC_INTEGRATIONS_ENTER_THE_ADDRESS_TO_SEND_TO))
        } else if events == [false; 3] {
            Some(i18n::t(i18n::MAC_INTEGRATIONS_CHOOSE_AT_LEAST_ONE_KIND_OF))
        } else {
            None
        };
        if let Some(why) = problem {
            self.settings.error = Some(why.into());
            return cx.notify();
        }
        match id {
            None => {
                let fut = self.webhooks_api().webhook_add(url, events);
                self.webhook_request(fut, cx, |t, secret, cx| t.show_webhook_secret(secret, cx));
            }
            Some(id) => {
                let fut = self.webhooks_api().webhook_edit(id, url, events);
                self.webhook_request(fut, cx, |t, (), cx| t.close_settings_dialog(cx));
            }
        }
    }

    /// Run a request a dialog waits for: it stays open with the error when that fails, and
    /// the list is read again after.
    fn webhook_request<T: 'static>(
        &mut self,
        fut: impl Future<Output = Result<T, String>> + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.settings.busy = true;
        self.settings.error = None;
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.busy = false;
                match res {
                    Ok(answer) => {
                        done(t, answer, cx);
                        t.load_webhooks(cx);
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

    /// The secret cannot be asked for again, so it is shown wherever the dialog was.
    fn show_webhook_secret(&mut self, secret: WebhookSecret, cx: &mut Context<Self>) {
        if self.view == View::Settings(TITLE) {
            self.settings.menu = None;
            self.settings.dialog = Some(Dialog::WebhookSecret(secret));
        } else {
            self.settings_toast(i18n::t(
                i18n::MAC_INTEGRATIONS_WEBHOOK_SECRET_CREATED_OPEN_SETTINGS_WEBHOOKS,
            ));
        }
        cx.notify();
    }

    pub(crate) fn replace_webhook_secret(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        let fut = self.webhooks_api().webhook_secret(id);
        self.webhook_request(fut, cx, |t, secret, cx| t.show_webhook_secret(secret, cx));
    }

    pub(crate) fn remove_webhook(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        let fut = self.webhooks_api().webhook_remove(id);
        self.webhook_request(fut, cx, |t, (), cx| {
            t.close_settings_dialog(cx);
            t.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOK_DELETED));
        });
    }

    pub(crate) fn test_webhook(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let fut = self.webhooks_api().webhook_test(id);
        self.webhook_request(fut, cx, |t, (), _| {
            t.settings_toast(i18n::t(
                i18n::MAC_INTEGRATIONS_TEST_DELIVERY_QUEUED_IT_LEAVES_WITHIN,
            ));
        });
    }

    pub(crate) fn set_webhook_enabled(&mut self, id: Uuid, on: bool, cx: &mut Context<Self>) {
        self.settings.webhooks.list.edit(|items| {
            let hooks = items.iter_mut().flat_map(|l| l.hooks.iter_mut());
            if let Some(h) = hooks.into_iter().find(|h| h.id == id) {
                h.enabled = on;
            }
        });
        cx.notify();
        if !self.settings.remote_enabled {
            return;
        }
        let fut = self.webhooks_api().webhook_enable(id, on);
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
                t.load_webhooks(cx);
            });
        })
        .detach();
    }
}
