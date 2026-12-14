//! Credits on the agent screen and Settings, Subscription, against a stand-in server: one that
//! bills, one that does not, and one too old to say.
use super::github_tests::wait;
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::click;
use crate::data::{SettingsPage, View};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value as J, json};
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

fn on_screen(vcx: &mut VisualTestContext, probe: &str) -> bool {
    vcx.update(|_, cx| ui::bounds_of(cx, probe)).is_some()
}

fn billing(enabled: bool) -> J {
    json!({
        "enabled": enabled, "plan": true, "seat": false, "seat_workspace_id": null,
        "member_since": 1, "credits_left": 312, "monthly_credits": 400,
        "storage_used_bytes": 5_242_880, "storage_limit_bytes": 1_073_741_824,
    })
}

/// A server from before `/me/billing`: every address is unknown.
fn older_server() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let _ = write!(
                stream,
                "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
        }
    });
    url
}

fn bills(state: Arc<Mutex<bool>>) -> String {
    super::stand_in::serve(state, |enabled, _, path, _| match path {
        "/me/billing" => billing(*enabled),
        _ => json!({}),
    })
}

/// Open the agent screen against `url` and wait for what the account says.
fn agent_screen(cx: &mut TestAppContext, url: String, check: impl FnOnce(&mut VisualTestContext)) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update(vcx, |t, _| {
        t.settings.remote_enabled = true;
        t.agent.api = Some(crate::api_client::ApiClient::new(
            url,
            "sess",
            Uuid::from_u128(1),
        ));
    });
    click(&view, vcx, "nav-agent");
    wait(&view, vcx, "the account", |t| {
        !t.settings.billing.items.is_empty()
    });
    settle(&view, vcx, false);
    check(vcx);
}

#[gpui::test]
fn the_credits_left_stand_in_the_composer_and_open_the_subscription(cx: &mut TestAppContext) {
    let _g = serial();
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let url = bills(Arc::new(Mutex::new(true)));
    view.update(vcx, |t, _| {
        t.nav.workspaces = vec![crate::app::WorkspaceInfo {
            id: t.workspace_id(),
            slug: "acme".into(),
            name: "Acme".into(),
        }];
        t.settings.remote_enabled = true;
        t.agent.api = Some(crate::api_client::ApiClient::new(
            url,
            "sess",
            Uuid::from_u128(1),
        ));
    });
    click(&view, vcx, "nav-agent");
    wait(&view, vcx, "the account", |t| t.billing_shown().is_some());
    settle(&view, vcx, false);
    assert!(on_screen(vcx, "agent-credits"));

    click(&view, vcx, "agent-credits");
    wait(&view, vcx, "the account read again", |t| {
        !t.settings.billing.loading
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Settings(SettingsPage::Subscription));
    });
    click(&view, vcx, "subscription-manage");
    let opened = vcx.opened_url().expect("the web page");
    assert!(opened.ends_with("/app/acme/settings/billing"), "{opened}");
}

#[gpui::test]
fn a_server_that_does_not_bill_shows_no_credits(cx: &mut TestAppContext) {
    let _g = serial();
    agent_screen(cx, bills(Arc::new(Mutex::new(false))), |vcx| {
        assert!(!on_screen(vcx, "agent-credits"));
    });
}

#[gpui::test]
fn an_older_server_shows_no_credits_and_no_error(cx: &mut TestAppContext) {
    let _g = serial();
    agent_screen(cx, older_server(), |vcx| {
        assert!(!on_screen(vcx, "agent-credits"));
    });
}
