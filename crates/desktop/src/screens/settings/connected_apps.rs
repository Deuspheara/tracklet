//! Settings, Connected apps: the apps the person allowed to use this workspace as them (by
//! signing in from the app and agreeing in the browser), what each may do and did lately, and
//! disconnecting one, which ends its access and its webhooks at once.
//!
//! Owns: `Tracklet::{render_connected_apps_page, load_connected_apps, connected_apps_capture}`.
//! Entry points: `render_connected_apps_page` (from `settings/mod.rs`), `settings_load_remote`.
//! Depends on: `widgets`, `remote` (the confirm dialog), `services::api_connected_apps`.
use super::*;
use crate::i18n;
use crate::services::api_connected_apps::ConnectedApp;

/// The second line of a row: who it is and what kind.
fn about(app: &ConnectedApp) -> String {
    let mut parts = vec![
        app.domain
            .clone()
            .unwrap_or_else(|| i18n::t(i18n::MAC_INTEGRATIONS_AN_APP_ON_ADEVICE).into()),
    ];
    parts.push(
        if app.assistant {
            i18n::t(i18n::MAC_INTEGRATIONS_ASSISTANT_CHANGES_FOLLOW_AGENT_RULES)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_AUTOMATION_CHANGES_AS_YOU)
        }
        .into(),
    );
    parts.join(" · ")
}

/// The third line: when it was connected, last used, and what it did.
fn activity(app: &ConnectedApp, now_ms: i64) -> String {
    let used = match app.last_used_at {
        None => i18n::t(i18n::MAC_INTEGRATIONS_NEVER_USED).to_string(),
        Some(at) => match ago(at.min(now_ms)) {
            a if a == i18n::t(i18n::MAC_DATA_NOW) => {
                i18n::t(i18n::MAC_INTEGRATIONS_USED_JUST_NOW).into()
            }
            a => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_USED_AGO), "time", a),
        },
    };
    let changes = match app.changes {
        1 => i18n::t(i18n::MAC_INTEGRATIONS_CHANGES_ONE).to_string(),
        n => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_CHANGES_MANY), "count", n),
    };
    let mut line = i18n::fill(
        &i18n::fill(
            &i18n::fill(
                i18n::t(i18n::MAC_INTEGRATIONS_CONNECTED_ON),
                "date",
                fmt_day(app.created_at / 86_400_000),
            ),
            "used",
            &used,
        ),
        "changes",
        &changes,
    );
    if app.webhooks > 0 {
        let words = if app.webhooks == 1 {
            i18n::MAC_ONBOARDING_WEBHOOKS_ONE
        } else {
            i18n::MAC_ONBOARDING_WEBHOOKS_MANY
        };
        line.push_str(" · ");
        line.push_str(&i18n::fill(i18n::t(words), "count", app.webhooks));
    }
    line
}

impl Tracklet {
    /// Fetch this workspace's connected apps.
    pub(crate) fn load_connected_apps(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let seq = self.settings.connected_apps.begin();
        let fut = self.settings_api().connected_apps();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.connected_apps.finish(seq, res);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_connected_apps_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(i18n::MAC_INTEGRATIONS_CONNECTED_APPS_INTRO));
        let list = self.settings.connected_apps.clone();
        let status = self.render_remote_status(
            &list,
            i18n::t(i18n::MAC_INTEGRATIONS_THE_CONNECTED_APPS),
            SettingsPage::ConnectedApps,
            cx,
        );
        let rows: Vec<AnyElement> = list
            .items
            .iter()
            .enumerate()
            .map(|(i, app)| self.render_connected_app_row(i, app, cx))
            .collect();
        let body = div()
            .child(intro)
            .children(status)
            .child(if rows.is_empty() {
                let empty = setting_row(
                    i18n::t(i18n::MAC_INTEGRATIONS_NO_APPS_CONNECTED),
                    Some(i18n::t(
                        i18n::MAC_INTEGRATIONS_APPS_SUCH_AS_AUTOMATION_PLATFORMS_AND,
                    )),
                    div().into_any_element(),
                    cx,
                );
                div()
                    .mt(px(24.))
                    .child(card(vec![empty.into_any_element()], cx))
                    .into_any_element()
            } else {
                div().mt(px(24.)).child(card(rows, cx)).into_any_element()
            });
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECTED_APPS),
            true,
            body.into_any_element(),
            cx,
        )
    }

    fn render_connected_app_row(
        &self,
        i: usize,
        app: &ConnectedApp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let line = |text: String, color| {
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(t.text.small)
                .text_color(color)
                .child(text)
        };
        let confirm = Confirm::DisconnectApp {
            id: app.id,
            name: app.name.clone(),
        };
        let key = format!("app-disconnect-{i}");
        let disconnect = button(
            SharedString::from(key.clone()),
            i18n::t(i18n::MAC_INTEGRATIONS_DISCONNECT),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.open_remote_confirm(confirm.clone(), cx)
        }));
        let name = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(app.name.clone()),
            )
            .children(app.unverified.then(|| {
                state_pill(
                    i18n::t(i18n::MAC_INTEGRATIONS_UNVERIFIED),
                    Some(t.colors.warn),
                    cx,
                )
            }));
        let scopes = (!app.scopes.is_empty()).then(|| {
            div()
                .mt(px(4.))
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .children(app.scopes.iter().map(|scope| {
                    div()
                        .px(px(6.))
                        .rounded(t.radii.sm)
                        .border_1()
                        .border_color(t.colors.border_subtle)
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(scope.clone())
                }))
        });
        div()
            .min_h(px(68.))
            .px(px(12.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(tile("external-link", cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(name)
                    .child(line(about(app), t.colors.text_meta))
                    .child(line(
                        activity(app, display_now_ms()),
                        t.colors.text_tertiary,
                    ))
                    .children(scopes),
            )
            .child(disconnect.when(ui::probes_enabled(), |d| d.child(ui::probe(key))))
            .into_any_element()
    }

    /// Captures: two apps (`--state apps-empty`: none; `apps-confirm`: disconnecting one).
    pub(crate) fn connected_apps_capture(&mut self, state: Option<&str>) {
        let now = display_now_ms();
        let (hour, day) = (3_600_000, 86_400_000);
        let apps = vec![
            ConnectedApp {
                id: Uuid::from_u128(1),
                name: "Flows".into(),
                domain: Some("flows.example.com".into()),
                unverified: false,
                assistant: false,
                scopes: vec!["read".into(), "write".into(), "webhooks".into()],
                created_at: now - 12 * day,
                last_used_at: Some(now - 2 * hour),
                changes: 18,
                webhooks: 2,
            },
            ConnectedApp {
                id: Uuid::from_u128(2),
                name: "Desk assistant".into(),
                domain: None,
                unverified: true,
                assistant: true,
                scopes: vec!["read".into(), "write".into()],
                created_at: now - 3 * day,
                last_used_at: None,
                changes: 0,
                webhooks: 0,
            },
        ];
        let seq = self.settings.connected_apps.begin();
        let shown = if state == Some("apps-empty") {
            vec![]
        } else {
            apps
        };
        self.settings.connected_apps.finish(seq, Ok(shown));
        if state == Some("apps-confirm") {
            self.settings.dialog = Some(Dialog::Confirm(Confirm::DisconnectApp {
                id: Uuid::from_u128(1),
                name: "Flows".into(),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> ConnectedApp {
        ConnectedApp {
            id: Uuid::nil(),
            name: "Flows".into(),
            domain: Some("flows.example".into()),
            unverified: false,
            assistant: false,
            scopes: vec!["read".into(), "webhooks".into()],
            created_at: 0,
            last_used_at: None,
            changes: 1,
            webhooks: 2,
        }
    }

    #[test]
    fn a_row_says_who_it_is_and_what_it_did() {
        let mut a = app();
        assert_eq!(about(&a), "flows.example · Automation: changes as you");
        assert!(activity(&a, 0).ends_with("never used · 1 change in 30 days · 2 webhooks"));
        a.domain = None;
        a.unverified = true;
        a.assistant = true;
        a.scopes.clear();
        assert_eq!(
            about(&a),
            "An app on a device · Assistant: changes follow agent rules"
        );
    }
}
