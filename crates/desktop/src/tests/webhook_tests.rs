//! The webhooks settings page with real clicks and keys, against a stand-in server: add one,
//! copy its secret, turn it off, test, edit, replace the secret and delete.
use super::github_tests::{clipboard, wait};
use super::sidebar_click_tests::click;
use super::*;
use crate::data::SettingsPage;
use crate::screens::settings::Dialog;
use serde_json::{Value as J, json};
use std::sync::{Arc, Mutex};

const WS: Uuid = Uuid::from_u128(1);
const HOOK: Uuid = Uuid::from_u128(7);
const SECRET: &str = "tlwh_0123456789abcdef";

/// What the stand-in server holds, and the requests it saw (`METHOD path body`).
#[derive(Default)]
struct Server {
    /// The registered webhook: address, events, on.
    hook: Option<(String, J, bool)>,
    seen: Vec<String>,
}

impl Server {
    fn answer(&mut self, method: &str, path: &str, body: &str) -> J {
        self.seen.push(format!("{method} {path} {body}"));
        let root = format!("/workspaces/{WS}/webhooks");
        let tail = path.strip_prefix(&root).unwrap_or(path);
        let sent: J = serde_json::from_str(body).unwrap_or_default();
        match (method, tail) {
            ("GET", "") => {
                let hooks: Vec<J> = self
                    .hook
                    .iter()
                    .map(|(url, events, on)| {
                        json!({
                            "id": HOOK, "url": url, "events": events, "enabled": on,
                            "creator_is_admin": true, "waiting": 0, "failed": 0,
                            "latest": null,
                        })
                    })
                    .collect();
                json!({"configured": true, "webhooks": hooks})
            }
            ("POST", "") => {
                let url = sent["url"].as_str().unwrap().to_string();
                self.hook = Some((url, sent["events"].clone(), true));
                json!({"secret": SECRET})
            }
            ("PUT", _) => {
                let hook = self.hook.as_mut().unwrap();
                if let Some(on) = sent["enabled"].as_bool() {
                    hook.2 = on;
                }
                if let Some(url) = sent["url"].as_str() {
                    hook.0 = url.into();
                    hook.1 = sent["events"].clone();
                }
                json!({})
            }
            ("DELETE", _) => {
                self.hook = None;
                json!({})
            }
            ("POST", t) if t.ends_with("/secret") => json!({"secret": SECRET}),
            _ => json!({}),
        }
    }
}

#[gpui::test]
fn a_webhook_is_added_changed_and_deleted_from_its_page(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), Server::answer);
    view.update_in(vcx, |t, window, cx| {
        t.settings.remote_enabled = true;
        t.settings.webhooks.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
        t.open_settings_page(SettingsPage::Webhooks, window, cx);
    });
    let hook = |t: &Tracklet| t.settings.webhooks.hook(HOOK).cloned();
    wait(&view, vcx, "the empty list", |t| {
        t.settings
            .webhooks
            .current()
            .is_some_and(|l| l.hooks.is_empty())
    });

    // With nothing to send the dialog says so and asks the server for nothing.
    click(&view, vcx, "hook-add");
    vcx.simulate_input("https://hooks.acme.test/in");
    for event in ["issue", "comment", "project"] {
        click(&view, vcx, &format!("hook-event-{event}"));
    }
    click(&view, vcx, "dlg-ok");
    view.read_with(vcx, |t, _| assert!(t.settings.error.is_some()));
    assert_eq!(server.lock().unwrap().seen.len(), 1);
    click(&view, vcx, "hook-event-issue");
    click(&view, vcx, "hook-event-comment");
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "the secret", |t| {
        matches!(t.settings.dialog, Some(Dialog::WebhookSecret(_))) && hook(t).is_some()
    });
    click(&view, vcx, "hook-secret-copy");
    assert_eq!(clipboard(vcx), SECRET);
    click(&view, vcx, "hook-secret-done");
    view.read_with(vcx, |t, _| {
        assert!(t.settings.dialog.is_none());
        assert_eq!(hook(t).unwrap().events, [true, true, false]);
    });

    click(&view, vcx, "hook-on-0");
    wait(&view, vcx, "the server hearing it is off", |_| {
        server.lock().unwrap().hook.as_ref().is_some_and(|h| !h.2)
    });
    click(&view, vcx, "hook-on-0");
    wait(&view, vcx, "on again", |t| {
        hook(t).is_some_and(|h| h.enabled) && server.lock().unwrap().hook.as_ref().unwrap().2
    });

    // The menu, by keys: edit comes first, then the test.
    click(&view, vcx, "hook-more-0");
    vcx.simulate_keystrokes("home down enter");
    wait(&view, vcx, "the test queued", |_| {
        let s = server.lock().unwrap();
        s.seen.iter().any(|r| r.contains("/test"))
    });
    click(&view, vcx, "hook-more-0");
    vcx.simulate_keystrokes("home enter");
    view.read_with(vcx, |t, cx| {
        let url = t.settings.webhook_url.input.read(cx).text().to_string();
        assert_eq!(url, "https://hooks.acme.test/in");
    });
    vcx.simulate_keystrokes("cmd-a");
    vcx.simulate_input("https://hooks.acme.test/new");
    vcx.simulate_keystrokes("enter");
    wait(&view, vcx, "the new address", |t| {
        t.settings.dialog.is_none() && hook(t).is_some_and(|h| h.url.ends_with("/new"))
    });

    // A new secret and deleting both ask first.
    click(&view, vcx, "hook-more-0");
    vcx.simulate_keystrokes("end up enter");
    view.read_with(vcx, |t, _| {
        assert!(matches!(t.settings.dialog, Some(Dialog::Confirm(_))))
    });
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "the replaced secret", |t| {
        matches!(t.settings.dialog, Some(Dialog::WebhookSecret(_)))
    });
    click(&view, vcx, "hook-secret-done");
    click(&view, vcx, "hook-more-0");
    vcx.simulate_keystrokes("end enter");
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "gone", |t| {
        t.settings.dialog.is_none()
            && t.settings
                .webhooks
                .current()
                .is_some_and(|l| l.hooks.is_empty())
    });
    let seen = server.lock().unwrap().seen.clone();
    for wanted in [
        format!("PUT /workspaces/{WS}/webhooks/{HOOK} {{\"enabled\":false}}"),
        format!("POST /workspaces/{WS}/webhooks/{HOOK}/secret "),
        format!("DELETE /workspaces/{WS}/webhooks/{HOOK} "),
    ] {
        assert!(seen.iter().any(|r| r == &wanted), "{wanted}: {seen:#?}");
    }
}
