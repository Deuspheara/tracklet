//! The Slack part of the Notifications page (ADR 0032): link your own Slack account in the
//! browser, unlink it, and switch your notifications in Slack on or off (each kind is chosen on
//! the web). Shown once Slack is connected to the workspace.
//!
//! Owns: `render_slack_notifications`, `load_slack`, `link_slack`, `unlink_slack`, `send_to_slack`.
//! Entry points: the Notifications page (`settings_load_remote`).
//! Depends on: `services::api_slack`.
use super::*;
use crate::i18n;
use crate::services::api_slack::SlackMine;

impl Tracklet {
    /// Read the person's Slack link.
    pub(crate) fn load_slack(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let fut = self.settings_api().slack_mine();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                // A server before ADR 0032 has no such address: the part stays hidden.
                t.settings.slack = res.ok();
                cx.notify();
            });
        })
        .detach();
    }

    fn after_slack(&mut self, res: Result<SlackMine, String>, cx: &mut Context<Self>) {
        match res {
            Ok(mine) => {
                self.settings.slack = Some(mine);
                self.settings.error = None;
            }
            Err(e) => self.settings.error = Some(e),
        }
        cx.notify();
    }

    /// Sign in to Slack in the browser; the page is read again when the window is back.
    fn link_slack(&mut self, cx: &mut Context<Self>) {
        let fut = self.settings_api().slack_link();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| match res {
                Ok(url) => cx.open_url(&url),
                Err(e) => {
                    t.settings.error = Some(e);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn unlink_slack(&mut self, cx: &mut Context<Self>) {
        let unlink = self.settings_api().slack_unlink();
        let read = self.settings_api().slack_mine();
        cx.spawn(async move |this, cx| {
            let res = match unlink.await {
                Ok(()) => read.await,
                Err(e) => Err(e),
            };
            let _ = this.update(cx, |t, cx| t.after_slack(res, cx));
        })
        .detach();
    }

    fn send_to_slack(&mut self, on: bool, cx: &mut Context<Self>) {
        let fut = self.settings_api().slack_send(on);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| t.after_slack(res, cx));
        })
        .detach();
    }

    pub(super) fn render_slack_notifications(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let mine = self.settings.slack.clone().filter(|m| m.available)?;
        let mut rows = vec![];
        if mine.linked {
            let unlink = button(
                "slack-unlink",
                i18n::t(i18n::MAC_INTEGRATIONS_UNLINK),
                BtnKind::Secondary,
                false,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.unlink_slack(cx)));
            let name = mine
                .account
                .clone()
                .unwrap_or_else(|| i18n::t(i18n::MAC_INTEGRATIONS_SLACK_ACCOUNT).into());
            rows.push(
                setting_row(
                    &name,
                    Some(i18n::t(i18n::MAC_INTEGRATIONS_LINKED)),
                    unlink.into_any_element(),
                    cx,
                )
                .into_any_element(),
            );
            let on = mine.on();
            let switch = toggle("switch:slack", on, false, cx)
                .accessibility_label(i18n::t(i18n::MAC_INTEGRATIONS_NOTIFICATIONS_IN_SLACK))
                .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                    this.send_to_slack(!on, cx)
                }));
            rows.push(
                setting_row(
                    i18n::t(i18n::MAC_INTEGRATIONS_NOTIFICATIONS_IN_SLACK),
                    Some(i18n::t(
                        i18n::MAC_INTEGRATIONS_WHAT_REACHES_YOUR_INBOX_IS_ALSO,
                    )),
                    switch.into_any_element(),
                    cx,
                )
                .into_any_element(),
            );
        } else {
            let link = button(
                "slack-link",
                i18n::t(i18n::MAC_INTEGRATIONS_LINK_SLACK_ACCOUNT),
                BtnKind::Primary,
                false,
                cx,
            )
            .tooltip_with_shortcut(
                i18n::t(i18n::MAC_INTEGRATIONS_OPENS_SLACK_SSIGN_IN_IN),
                None,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.link_slack(cx)));
            rows.push(
                setting_row(
                    i18n::t(i18n::MAC_INTEGRATIONS_SLACK_ACCOUNT),
                    Some(i18n::t(i18n::MAC_INTEGRATIONS_NOT_LINKED_LINK_IT_TO_BE)),
                    link.into_any_element(),
                    cx,
                )
                .into_any_element(),
            );
        }
        Some(
            div()
                .child(section_head(i18n::t(i18n::MAC_INTEGRATIONS_SLACK), None, cx).mt(px(45.)))
                .child(card(rows, cx))
                .into_any_element(),
        )
    }
}
