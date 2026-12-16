//! Settings, Subscription: the plan, the AI credits and the storage of the person's account, as
//! the server counts them. Nothing is sold here: one button opens the web app's billing page.
//!
//! Owns: `Tracklet::{render_subscription_page, load_billing, window_came_back, billing_shown,
//! subscription_capture}`.
//! Entry points: `render_subscription_page` (from `settings/mod.rs`), `settings_load_remote`,
//! the agent screen (`load_billing`, `billing_shown`).
//! Depends on: `widgets`, `services::api_billing`, `shared::agent_words`.
use super::*;
use crate::data::View;
use crate::i18n;
use crate::screens::shared::agent_words;
use crate::services::api_billing::Billing;

const MB: i64 = 1024 * 1024;

/// `512 MB`, `1.5 GB`.
fn size(bytes: i64) -> String {
    let (unit, per) = if bytes >= 1024 * MB {
        (i18n::MAC_SETTINGS_GIGABYTES, 1024 * MB)
    } else {
        (i18n::MAC_SETTINGS_MEGABYTES, MB)
    };
    let tenths = (bytes.max(0) * 10 + per / 2) / per;
    let mut amount = (tenths / 10).to_string();
    if tenths % 10 != 0 {
        amount = format!(
            "{amount}{}{}",
            i18n::t(i18n::MAC_SETTINGS_DECIMAL),
            tenths % 10
        );
    }
    i18n::fill(i18n::t(unit), "amount", amount)
}

impl Tracklet {
    /// Ask the server what the account has (on every visit of a screen that shows it: a payment
    /// is made in the browser, and nothing reports it).
    pub(crate) fn load_billing(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled || self.settings.billing.loading {
            return;
        }
        let seq = self.settings.billing.begin();
        #[cfg(test)]
        let api = self
            .agent
            .api
            .clone()
            .unwrap_or_else(|| self.settings_api());
        #[cfg(not(test))]
        let api = self.settings_api();
        let fut = api.billing();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.billing.finish(seq, res.map(|b| vec![b]));
                cx.notify();
            });
        })
        .detach();
    }

    /// The app is in front again: a payment made in the browser is reported by nothing else.
    pub(crate) fn window_came_back(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.view,
            View::Agent(_) | View::Settings(SettingsPage::Subscription)
        ) {
            self.load_billing(cx);
        }
    }

    /// What the server last said, when it limits something.
    pub(crate) fn billing_shown(&self) -> Option<Billing> {
        self.settings
            .billing
            .items
            .first()
            .copied()
            .flatten()
            .filter(|b| b.enabled)
    }

    /// Sample account for the captures; `off` is a server that does not bill.
    pub(crate) fn subscription_capture(&mut self, state: Option<&str>) {
        let billing = Billing {
            enabled: state != Some("off"),
            plan: state != Some("free"),
            seat: false,
            credits_left: if state == Some("free") { 0 } else { 312 },
            monthly_credits: if state == Some("free") { 0 } else { 400 },
            storage_used_bytes: 1_288 * MB,
            storage_limit_bytes: Some(if state == Some("free") { 1_024 } else { 20_480 } * MB),
        };
        let seq = self.settings.billing.begin();
        self.settings.billing.finish(seq, Ok(vec![Some(billing)]));
    }

    pub(crate) fn render_subscription_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(i18n::MAC_SETTINGS_SUBSCRIPTION_INTRO));
        let account = self.settings.billing.clone();
        let status = self.render_remote_status(
            &account,
            i18n::t(i18n::MAC_SETTINGS_THE_SUBSCRIPTION),
            SettingsPage::Subscription,
            cx,
        );
        let value = |text: String| {
            div()
                .text_size(t.text.body)
                .text_color(t.colors.text)
                .child(text)
                .into_any_element()
        };
        let said = |title: i18n::Msg, hint: i18n::Msg, cx: &mut Context<Self>| {
            let row = setting_row(
                i18n::t(title),
                Some(i18n::t(hint)),
                div().into_any_element(),
                cx,
            );
            div().child(card(vec![row.into_any_element()], cx))
        };
        let body = match account.items.first() {
            None => None,
            Some(None) => Some(said(
                i18n::MAC_SETTINGS_NOT_SHOWN,
                i18n::MAC_SETTINGS_NOT_SHOWN_HINT,
                cx,
            )),
            Some(Some(b)) if !b.enabled => Some(said(
                i18n::MAC_SETTINGS_NOTHING_BILLED,
                i18n::MAC_SETTINGS_NOTHING_BILLED_HINT,
                cx,
            )),
            Some(Some(b)) => {
                let plan = i18n::t(if b.seat {
                    i18n::MAC_SETTINGS_PLAN_SEAT
                } else if b.plan {
                    i18n::MAC_SETTINGS_PLAN_PAID
                } else {
                    i18n::MAC_SETTINGS_PLAN_FREE
                });
                let included = i18n::fill(
                    i18n::t(i18n::MAC_SETTINGS_CREDITS_INCLUDED),
                    "count",
                    agent_words::grouped(b.monthly_credits),
                );
                let stored = match b.storage_limit_bytes {
                    Some(limit) => i18n::fill(
                        &i18n::fill(
                            i18n::t(i18n::MAC_SETTINGS_STORAGE_OF),
                            "used",
                            size(b.storage_used_bytes),
                        ),
                        "limit",
                        size(limit),
                    ),
                    None => size(b.storage_used_bytes),
                };
                let rows = [
                    (i18n::MAC_SETTINGS_PLAN, None, plan.to_string()),
                    (
                        i18n::MAC_SETTINGS_CREDITS,
                        Some(included),
                        agent_words::credits_left(b.credits_left),
                    ),
                    (i18n::MAC_SETTINGS_STORAGE, None, stored),
                ]
                .into_iter()
                .map(|(title, hint, shown)| {
                    setting_row(i18n::t(title), hint.as_deref(), value(shown), cx)
                        .into_any_element()
                })
                .collect();
                let full = b
                    .storage_limit_bytes
                    .filter(|limit| *limit > 0)
                    .map(|limit| (b.storage_used_bytes as f32 / limit as f32).clamp(0., 1.));
                let bar = full.map(|full| {
                    div()
                        .mt(px(12.))
                        .h(px(6.))
                        .w_full()
                        .rounded_full()
                        .bg(t.colors.accent_soft)
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(full))
                                .rounded_full()
                                .bg(t.colors.accent),
                        )
                });
                Some(div().child(card(rows, cx)).children(bar))
            }
        };
        let billed = self.billing_shown().is_some();
        let manage = billed.then(|| {
            div().mt(px(16.)).flex().child(
                button(
                    "subscription-manage",
                    i18n::t(i18n::MAC_SETTINGS_MANAGE_ON_WEB),
                    BtnKind::Primary,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    let address = this.web_settings_address("billing");
                    cx.open_url(&address);
                    this.settings_toast(i18n::t(i18n::MAC_SETTINGS_CONTINUE_IN_YOUR_BROWSER));
                    cx.notify();
                })),
            )
        });
        let body = div()
            .child(intro)
            .children(status)
            .children(body.map(|b| b.mt(px(24.))))
            .children(manage)
            .into_any_element();
        self.render_settings_frame(SettingsPage::Subscription.title(), true, body, cx)
    }
}
