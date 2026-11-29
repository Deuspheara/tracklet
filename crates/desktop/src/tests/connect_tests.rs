//! The "Connect agents" page with real clicks, against a stand-in server: make a key for an agent
//! and for oneself, copy the setup of each kind of tool, and leave.
use super::github_tests::{clipboard, wait};
use super::sidebar_click_tests::click;
use super::*;
use crate::data::{McpClient, SettingsPage};
use serde_json::{Value as J, json};
use std::sync::{Arc, Mutex};

const WS: Uuid = Uuid::from_u128(1);

/// The requests seen (`METHOD path body`).
#[derive(Default)]
struct Server {
    seen: Vec<String>,
}

impl Server {
    fn answer(&mut self, method: &str, path: &str, body: &str) -> J {
        self.seen.push(format!("{method} {path} {body}"));
        let n = self.seen.len();
        if path.ends_with("/agents") {
            json!({"agent_id": Uuid::from_u128(9), "token": format!("agt_secret{n}")})
        } else {
            json!({"token": format!("pat_secret{n}")})
        }
    }
}

#[gpui::test]
fn a_key_is_made_and_its_setup_copied(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), Server::answer);
    let teams = view.update_in(vcx, |t, window, cx| {
        t.settings.connect.api = Some(crate::api_client::ApiClient::new(url.clone(), "sess", WS));
        t.open_settings_page(SettingsPage::Connect, window, cx);
        t.lookup.teams.iter().map(|t| t.id).collect::<Vec<_>>()
    });
    assert!(!teams.is_empty());

    // Without a key the setup can be copied, with the place for one marked.
    click(&view, vcx, "connect-copy");
    let text = clipboard(vcx);
    assert!(text.contains(&format!("{url}/mcp ")), "{text}");
    assert!(text.contains("Bearer <your key>"), "{text}");

    // An agent is made a member of every team in sight, or it could read nothing.
    click(&view, vcx, "connect-create");
    wait(&view, vcx, "the key", |t| t.settings.connect.key.is_some());
    let sent = server.lock().unwrap().seen[0].clone();
    assert!(
        sent.starts_with(&format!("POST /workspaces/{WS}/agents ")),
        "{sent}"
    );
    for team in &teams {
        assert!(sent.contains(&team.to_string()), "{sent}");
    }
    assert!(sent.contains("read write comment"), "{sent}");
    click(&view, vcx, "connect-copy");
    assert!(clipboard(vcx).contains("Bearer agt_secret1\""));

    // The same key serves another tool.
    click(
        &view,
        vcx,
        &format!("connect-client-{}", McpClient::Codex as usize),
    );
    click(&view, vcx, "connect-copy");
    let text = clipboard(vcx);
    assert!(text.starts_with("[mcp_servers.tracklet]"), "{text}");
    assert!(text.contains("Bearer agt_secret1"), "{text}");

    // Other choices drop the key; read only takes the read-only address.
    click(&view, vcx, "connect-acts-You");
    view.read_with(vcx, |t, _| assert!(t.settings.connect.key.is_none()));
    click(&view, vcx, "connect-read-only");
    click(&view, vcx, "connect-create");
    wait(&view, vcx, "the personal key", |t| {
        t.settings.connect.key.as_ref().is_some_and(|k| !k.agent)
    });
    let sent = server.lock().unwrap().seen[1].clone();
    assert!(
        sent.starts_with(&format!("POST /workspaces/{WS}/tokens ")),
        "{sent}"
    );
    assert!(sent.contains("\"scopes\":\"read\""), "{sent}");
    click(&view, vcx, "connect-copy");
    let text = clipboard(vcx);
    assert!(text.contains(&format!("{url}/mcp/readonly")), "{text}");
    assert!(text.contains("Bearer pat_secret2"), "{text}");

    // Leaving the page forgets the key, back and forward through the history included.
    view.update_in(vcx, |t, window, cx| {
        t.go_back(window, cx);
        assert_ne!(t.view, View::Settings(SettingsPage::Connect));
        assert!(t.settings.connect.key.is_none());
        t.go_forward(window, cx);
        assert_eq!(t.view, View::Settings(SettingsPage::Connect));
    });
    click(&view, vcx, "connect-create");
    wait(&view, vcx, "another key", |t| {
        t.settings.connect.key.is_some()
    });
    click(&view, vcx, "connect-manage");
    view.update_in(vcx, |t, window, cx| {
        assert!(t.settings.connect.key.is_none());
        t.open_settings_page(SettingsPage::Connect, window, cx);
        assert!(t.settings.connect.key.is_none());
    });
}

#[gpui::test]
fn every_choice_fits_a_phone(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    vcx.simulate_resize(gpui::size(gpui::px(360.), gpui::px(1400.)));
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Connect, window, cx);
        // The sidebar covers a phone's page while it is open.
        t.nav.sidebar_collapsed = true;
    });
    // The last tool is reachable: the bar wraps instead of running off the window.
    click(
        &view,
        vcx,
        &format!("connect-client-{}", McpClient::Other as usize),
    );
    view.read_with(vcx, |t, _| {
        assert_eq!(t.settings.connect.client, McpClient::Other)
    });
    for name in ["connect-copy", "connect-create", "connect-manage"] {
        let b = vcx
            .update(|_, cx| ui::bounds_of(cx, name))
            .unwrap_or_else(|| panic!("{name} is not on screen"));
        assert!(
            b.right() <= gpui::px(360.),
            "{name} ends at {:?}",
            b.right()
        );
    }
}
