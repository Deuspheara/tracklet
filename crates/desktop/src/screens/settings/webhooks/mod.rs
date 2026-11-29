//! The webhooks settings page: the registered addresses with their switch, what they hear and
//! how the latest delivery went, and the menu of each (edit, test, new secret, delete).
//!
//! Owns: `Tracklet::render_webhooks_page`. Parts: `dialog` (the form and the secret shown
//! once), `actions`, `state`, `capture`.
//! Entry points: `render_webhooks_page` (from `settings/mod.rs`).
//! Depends on: `widgets`, `services::api_webhooks`.
use super::*;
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
        .filter_map(|((_, label), on)| on.then_some(*label))
        .collect();
    let mut parts = vec![hears.join(", ")];
    let mut trouble = false;
    if !h.creator_is_admin {
        parts.push("Paused: whoever added it no longer administers the workspace".into());
        trouble = true;
    } else if !h.enabled {
        parts.push("Off".into());
    } else if let Some(a) = &h.latest {
        let ago = ago((now_ms - a.at).max(0));
        if a.ok {
            parts.push(format!("Delivered {ago}"));
        } else {
            parts.push(format!("Last try {ago}: {}", a.outcome));
            trouble = true;
        }
    } else {
        parts.push("Nothing sent yet".into());
    }
    if h.waiting > 0 {
        parts.push(format!("{} waiting", h.waiting));
    }
    if h.failed > 0 {
        parts.push(format!("{} given up", h.failed));
    }
    (parts.join(" · "), trouble)
}

/// "just now", "5m ago".
fn ago(ms: i64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0 => "just now".into(),
        1..60 => format!("{minutes}m ago"),
        60..1440 => format!("{}h ago", minutes / 60),
        _ => format!("{}d ago", minutes / 1440),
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
            .child(
                "Have the server post a signed JSON event to your own service when issues, \
                 comments or projects change. What is not accepted is tried again for about \
                 15 hours.",
            );
        let mut body = div().child(intro);
        let current = self.settings.webhooks.current().cloned();
        let list = self.settings.webhooks.list.clone();
        let status = self.render_remote_status(&list, "the webhooks", SettingsPage::Webhooks, cx);
        if !admin {
            body = body.child(self.webhooks_notice(
                "Managed by admins",
                "Ask an owner or admin of the workspace to add a webhook.",
                cx,
            ));
        } else {
            body = body.children(status);
            match current {
                None => {}
                Some(l) if !l.configured => {
                    body = body.child(self.webhooks_notice(
                        "The server cannot sign deliveries yet",
                        "Set SECRET_KEY (at least 32 random characters) on the server and \
                         restart it.",
                        cx,
                    ));
                }
                Some(l) => body = body.child(self.render_webhook_list(&l, cx)),
            }
        }
        self.render_settings_frame("Webhooks", true, body.into_any_element(), cx)
    }

    fn webhooks_notice(&self, title: &str, text: &str, cx: &mut Context<Self>) -> gpui::Div {
        let row = setting_row(title, Some(text), div().into_any_element(), cx);
        div()
            .mt(px(24.))
            .child(card(vec![row.into_any_element()], cx))
    }

    fn render_webhook_list(&mut self, list: &WebhookList, cx: &mut Context<Self>) -> gpui::Div {
        let add =
            button("hook-add", "Add webhook", BtnKind::Primary, false, cx).on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| this.open_webhook_dialog(None, window, cx),
            ));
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
                    "No webhooks yet",
                    "An address added here hears of changes made from then on.",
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
            .accessibility_label(format!("Send to {}", h.url))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.set_webhook_enabled(id, !on, cx)
            }));
        let menu = Menu::Webhook(id);
        let open = self.settings.menu.as_ref() == Some(&menu);
        let key = format!("hook-more-{i}");
        let more = ui::icon_btn(SharedString::from(key.clone()), "ellipsis", cx)
            .accessibility_label("Webhook actions")
            .child(ui::trigger_bounds(key.clone()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.menu = (!open).then(|| menu.clone());
                cx.notify();
            }));
        div()
            .min_h(px(60.))
            .px(px(12.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(ui::FONT_MONO)
                            .text_size(t.text.small)
                            .text_color(t.colors.text)
                            .child(h.url.clone()),
                    )
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(if trouble {
                                t.colors.danger
                            } else {
                                t.colors.text_meta
                            })
                            .child(text),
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
            "Edit…",
            false,
            None,
            cx,
            move |this, window, cx| this.open_webhook_dialog(Some(id), window, cx),
        )];
        if h.enabled {
            items.push(settings_menu_item(
                "hook-test",
                "Send a test",
                false,
                None,
                cx,
                move |this, _, cx| this.test_webhook(id, cx),
            ));
        }
        items.push(settings_menu_item(
            "hook-rotate",
            "New secret…",
            false,
            None,
            cx,
            move |this, _, cx| this.open_remote_confirm(Confirm::RotateWebhookSecret(id), cx),
        ));
        items.push(settings_menu_item(
            "hook-delete",
            "Delete…",
            true,
            None,
            cx,
            move |this, _, cx| this.open_remote_confirm(Confirm::DeleteWebhook(id), cx),
        ));
        settings_menu(
            "Webhook actions",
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
