//! The webhooks settings page: the registered addresses with their switch, what they hear and
//! how the latest delivery went, and the menu of each (edit, test, new secret, delete).
//!
//! Owns: `Tracklet::render_webhooks_page`. Parts: `dialog` (the form and the secret shown
//! once), `actions`, `state`, `capture`.
//! Entry points: `render_webhooks_page` (from `settings/mod.rs`).
//! Depends on: `widgets`, `services::api_webhooks`.
use super::*;
use crate::i18n;
use crate::services::api_webhooks::{WEBHOOK_EVENTS, Webhook, WebhookList};

mod actions;
mod capture;
mod dialog;
mod state;

pub use state::WebhookSettings;

/// Record where a control is, so that captures and tests can aim at it.
fn probed<E: ParentElement + FluentBuilder>(el: E, key: impl Into<String>) -> E {
    let key = key.into();
    el.when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
}

/// What it hears and how it goes, and whether the latter is trouble.
fn describe(h: &Webhook, now_ms: i64) -> (String, bool) {
    let hears: Vec<&str> = WEBHOOK_EVENTS
        .iter()
        .zip(h.events)
        .filter_map(|((_, label), on)| on.then_some(i18n::t(*label)))
        .collect();
    let mut parts = vec![hears.join(", ")];
    let mut trouble = false;
    if !h.creator_is_admin {
        parts.push(i18n::t(i18n::MAC_INTEGRATIONS_PAUSED_WHOEVER_ADDED_IT_NO_LONGER).into());
        trouble = true;
    } else if !h.enabled {
        parts.push(i18n::t(i18n::MAC_INTEGRATIONS_OFF).into());
    } else if let Some(a) = &h.latest {
        let ago = ago((now_ms - a.at).max(0));
        if a.ok {
            parts.push(i18n::fill(
                i18n::t(i18n::MAC_INTEGRATIONS_DELIVERED),
                "time",
                &ago,
            ));
        } else {
            parts.push(i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_LAST_TRY), "time", &ago),
                "outcome",
                &a.outcome,
            ));
            trouble = true;
        }
    } else {
        parts.push(i18n::t(i18n::MAC_INTEGRATIONS_NOTHING_SENT_YET).into());
    }
    if h.waiting > 0 {
        parts.push(i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_WAITING),
            "count",
            h.waiting,
        ));
    }
    if h.failed > 0 {
        parts.push(i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_GIVEN_UP),
            "count",
            h.failed,
        ));
    }
    (parts.join(" · "), trouble)
}

/// The site an address points at, or the address itself when there is none to read.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let name = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let name = name.rsplit_once('@').map_or(name, |(_, host)| host);
    if name.is_empty() { url } else { name }
}

/// "just now", "5m ago".
fn ago(ms: i64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0 => i18n::t(i18n::MAC_INTEGRATIONS_JUST_NOW).into(),
        1..60 => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_MINUTES_AGO), "n", minutes),
        60..1440 => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_HOURS_AGO), "n", minutes / 60),
        _ => i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_DAYS_AGO),
            "n",
            minutes / 1440,
        ),
    }
}

impl Tracklet {
    pub(crate) fn render_webhooks_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOKS_INTRO));
        let mut body = div().child(intro);
        let current = self.settings.webhooks.current().cloned();
        let list = self.settings.webhooks.list.clone();
        let status = self.render_remote_status(
            &list,
            i18n::t(i18n::MAC_INTEGRATIONS_THE_WEBHOOKS),
            SettingsPage::Webhooks,
            cx,
        );
        if !admin {
            body = body.child(self.webhooks_notice(
                i18n::t(i18n::MAC_INTEGRATIONS_MANAGED_BY_ADMINS),
                i18n::t(i18n::MAC_INTEGRATIONS_ASK_AN_OWNER_OR_ADMIN_OF3),
                cx,
            ));
        } else {
            body = body.children(status);
            match current {
                None => {}
                Some(l) if !l.configured => {
                    body = body.child(self.webhooks_notice(
                        i18n::t(i18n::MAC_INTEGRATIONS_THE_SERVER_CANNOT_SIGN_DELIVERIES_YET),
                        i18n::t(i18n::MAC_INTEGRATIONS_SET_SECRET_KEY),
                        cx,
                    ));
                }
                Some(l) => body = body.child(self.render_webhook_list(&l, cx)),
            }
        }
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOKS),
            true,
            body.into_any_element(),
            cx,
        )
    }

    fn webhooks_notice(&self, title: &str, text: &str, cx: &mut Context<Self>) -> gpui::Div {
        let row = setting_row(title, Some(text), div().into_any_element(), cx);
        div()
            .mt(px(24.))
            .child(card(vec![row.into_any_element()], cx))
    }

    fn render_webhook_list(&mut self, list: &WebhookList, cx: &mut Context<Self>) -> gpui::Div {
        let add = button(
            "hook-add",
            i18n::t(i18n::MAC_INTEGRATIONS_ADD_WEBHOOK2),
            BtnKind::Primary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.open_webhook_dialog(None, window, cx)
        }));
        let rows: Vec<AnyElement> = list
            .hooks
            .iter()
            .enumerate()
            .map(|(i, h)| self.render_webhook_row(i, h, cx))
            .collect();
        let menu = match self.settings.menu {
            Some(Menu::Webhook(id)) => list
                .hooks
                .iter()
                .position(|h| h.id == id)
                .and_then(|i| self.render_webhook_menu(i, &list.hooks[i], cx)),
            _ => None,
        };
        div()
            .child(
                div()
                    .mt(px(24.))
                    .mb(px(12.))
                    .flex()
                    .child(probed(add, "hook-add")),
            )
            .child(if rows.is_empty() {
                self.webhooks_notice(
                    i18n::t(i18n::MAC_INTEGRATIONS_NO_WEBHOOKS_YET),
                    i18n::t(i18n::MAC_INTEGRATIONS_AN_ADDRESS_ADDED_HERE_HEARS_OF),
                    cx,
                )
                .mt(px(0.))
                .into_any_element()
            } else {
                card(rows, cx).into_any_element()
            })
            .children(menu)
    }

    fn render_webhook_row(&mut self, i: usize, h: &Webhook, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let (id, on) = (h.id, h.enabled);
        let (text, trouble) = describe(h, display_now_ms());
        let switch = toggle(eid("hook-on", id), on, false, cx)
            .accessibility_label(i18n::fill(
                i18n::t(i18n::MAC_INTEGRATIONS_SEND_TO),
                "url",
                &h.url,
            ))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.set_webhook_enabled(id, !on, cx)
            }));
        let menu = Menu::Webhook(id);
        let open = self.settings.menu.as_ref() == Some(&menu);
        let key = format!("hook-more-{i}");
        let more = ui::icon_btn(SharedString::from(key.clone()), "ellipsis", cx)
            .accessibility_label(i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOK_ACTIONS))
            .child(ui::trigger_bounds(key.clone()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.menu = (!open).then(|| menu.clone());
                cx.notify();
            }));
        let site = host(&h.url);
        let dot = if trouble {
            t.colors.danger
        } else if h.enabled && h.latest.is_some() {
            t.colors.ok
        } else {
            t.colors.text_tertiary
        };
        div()
            .min_h(px(68.))
            .px(px(12.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(tile("send", cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(site.to_string()),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(ui::FONT_MONO)
                            .text_size(t.text.small)
                            .text_color(t.colors.text_meta)
                            .child(h.url.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(6.))
                            .child(
                                div()
                                    .mt(px(6.))
                                    .size(px(6.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(dot),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(t.text.small)
                                    .text_color(if trouble {
                                        t.colors.danger
                                    } else {
                                        t.colors.text_meta
                                    })
                                    .child(text),
                            ),
                    ),
            )
            .child(probed(switch, format!("hook-on-{i}")))
            .child(probed(more, key))
            .into_any_element()
    }

    fn render_webhook_menu(
        &self,
        i: usize,
        h: &Webhook,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let id = h.id;
        let mut items = vec![settings_menu_item(
            "hook-edit",
            i18n::t(i18n::MAC_INTEGRATIONS_EDIT),
            false,
            None,
            cx,
            move |this, window, cx| this.open_webhook_dialog(Some(id), window, cx),
        )];
        if h.enabled {
            items.push(settings_menu_item(
                "hook-test",
                i18n::t(i18n::MAC_INTEGRATIONS_SEND_ATEST),
                false,
                None,
                cx,
                move |this, _, cx| this.test_webhook(id, cx),
            ));
        }
        items.push(settings_menu_item(
            "hook-rotate",
            i18n::t(i18n::MAC_INTEGRATIONS_NEW_SECRET),
            false,
            None,
            cx,
            move |this, _, cx| this.open_remote_confirm(Confirm::RotateWebhookSecret(id), cx),
        ));
        items.push(settings_menu_item(
            "hook-delete",
            i18n::t(i18n::MAC_INTEGRATIONS_DELETE),
            true,
            None,
            cx,
            move |this, _, cx| this.open_remote_confirm(Confirm::DeleteWebhook(id), cx),
        ));
        settings_menu(
            i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOK_ACTIONS),
            &format!("hook-more-{i}"),
            180.,
            true,
            items,
            cx,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::api_webhooks::Attempt;

    #[test]
    fn a_row_is_named_after_the_site_it_calls() {
        assert_eq!(host("https://hooks.example.com/a?b=1"), "hooks.example.com");
        assert_eq!(host("https://user@example.org:8443"), "example.org:8443");
        assert_eq!(host("not an address"), "not an address");
    }

    #[test]
    fn a_row_says_how_its_deliveries_go() {
        let mut h = Webhook {
            id: Uuid::nil(),
            url: String::new(),
            events: [true, false, true],
            enabled: true,
            creator_is_admin: true,
            waiting: 2,
            failed: 0,
            latest: Some(Attempt {
                at: 0,
                outcome: "HTTP 500".into(),
                ok: false,
            }),
        };
        assert_eq!(
            describe(&h, 5 * 60_000),
            (
                "Issues, Projects · Last try 5m ago: HTTP 500 · 2 waiting".into(),
                true
            )
        );
        h.enabled = false;
        h.waiting = 0;
        assert_eq!(describe(&h, 0), ("Issues, Projects · Off".into(), false));
    }
}
