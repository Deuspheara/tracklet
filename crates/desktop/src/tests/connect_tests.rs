//! The "Connect agents" page with real clicks, against a stand-in server: make a key for an agent
//! and for oneself, name it, copy the setup of each kind of tool, and leave. Then an agent is
//! renamed from the API tokens page.
use super::github_tests::{clipboard, wait};
use super::sidebar_click_tests::click;
use super::*;
use crate::data::{McpClient, SettingsPage};
use crate::screens::settings::Dialog;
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
        let name = serde_json::from_str::<J>(body).unwrap_or_default()["name"].clone();
        if method == "PATCH" {
            json!({"agent_id": Uuid::from_u128(9), "name": name})
        } else if path.ends_with("/agents") {
            json!({"agent_id": Uuid::from_u128(9), "name": name, "token": format!("agt_secret{n}")})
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
        t.settings.api = Some(crate::api_client::ApiClient::new(url.clone(), "sess", WS));
        t.open_settings_page(SettingsPage::Connect, window, cx);
        t.lookup.teams.iter().map(|t| t.id).collect::<Vec<_>>()
    });
    assert!(!teams.is_empty());

    // Without a key the setup can be copied, with the place for one marked.
    click(&view, vcx, "connect-copy");
    let text = clipboard(vcx);
    assert!(text.contains(&format!("{url}/mcp ")), "{text}");
    assert!(text.contains("Bearer <your key>"), "{text}");

    // An agent is made a member of the teams its maker is in: the server refuses any other.
    let join = view.read_with(vcx, |t, _| {
        let row = Membership {
            id: Uuid::from_u128(0x7e01),
            user_id: t.me,
            team_id: Some(teams[0]),
            role: ROLE_MEMBER,
        };
        protocol::Op::Insert {
            model: ModelKind::Membership,
            id: row.id,
            fields: row.to_fields(),
        }
    });
    view.update(vcx, |t, cx| t.mutate(vec![join], cx));
    click(&view, vcx, "connect-create");
    wait(&view, vcx, "the key", |t| t.settings.connect.key.is_some());
    let sent = server.lock().unwrap().seen[0].clone();
    assert!(
        sent.starts_with(&format!("POST /workspaces/{WS}/agents ")),
        "{sent}"
    );
    assert!(sent.contains(&teams[0].to_string()), "{sent}");
    for team in &teams[1..] {
        assert!(!sent.contains(&team.to_string()), "{sent}");
    }
    assert!(sent.contains("read write comment"), "{sent}");
    // Named after the tool unless renamed; the next key gets the next name.
    assert!(sent.contains("\"name\":\"Claude Code\""), "{sent}");
    view.read_with(vcx, |t, cx| assert_eq!(t.connect_name(cx), "Claude Code 2"));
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
    for name in [
        "connect-copy",
        "connect-create",
        "connect-manage",
        "connect-name",
    ] {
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

/// Each bot shows up as itself: another tool suggests no name, a typed one is kept and sent, and
/// a name too long is refused before anything is asked (TRK-201).
#[gpui::test]
fn the_person_names_each_bot(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), Server::answer);
    view.update_in(vcx, |t, window, cx| {
        t.settings.api = Some(crate::api_client::ApiClient::new(url.clone(), "sess", WS));
        t.open_settings_page(SettingsPage::Connect, window, cx);
    });
    let name = |vcx: &mut VisualTestContext| view.read_with(vcx, |t, cx| t.connect_name(cx));
    let set = |vcx: &mut VisualTestContext, text: &str| {
        view.update(vcx, |t, cx| {
            let input = t.settings.connect_name.input.clone();
            input.update(cx, |i, cx| i.set_text(text, cx));
        })
    };
    assert_eq!(name(vcx), "Claude Code");

    // Another tool: no name to suggest, so nothing can be made until one is typed.
    click(
        &view,
        vcx,
        &format!("connect-client-{}", McpClient::Other as usize),
    );
    assert_eq!(name(vcx), "");
    click(&view, vcx, "connect-create");
    vcx.run_until_parked();
    assert!(server.lock().unwrap().seen.is_empty(), "nothing asked");

    // A typed name stays when another tool is chosen, and is sent trimmed.
    set(vcx, "  HomeControl App ");
    click(
        &view,
        vcx,
        &format!("connect-client-{}", McpClient::Codex as usize),
    );
    assert_eq!(name(vcx), "HomeControl App");
    click(&view, vcx, "connect-create");
    wait(&view, vcx, "the key", |t| t.settings.connect.key.is_some());
    let sent = server.lock().unwrap().seen[0].clone();
    assert!(sent.contains("\"name\":\"HomeControl App\""), "{sent}");
    view.read_with(vcx, |t, cx| {
        let key = t.settings.connect.key.as_ref().unwrap();
        assert_eq!(key.name, "HomeControl App");
        // The next one is named after the tool again.
        assert_eq!(t.connect_name(cx), "Codex");
    });

    // Too long: said at once, not sent.
    set(vcx, &"a".repeat(61));
    click(&view, vcx, "connect-create");
    vcx.run_until_parked();
    assert_eq!(server.lock().unwrap().seen.len(), 1);
    view.read_with(vcx, |t, _| {
        let said = t.settings.connect.error.as_deref().unwrap_or_default();
        assert!(said.contains("60 characters"), "{said}");
    });
}

#[gpui::test]
fn an_agent_is_renamed_from_its_key(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), Server::answer);
    let agent = Uuid::from_u128(9);
    view.update_in(vcx, |t, window, cx| {
        t.settings.api = Some(crate::api_client::ApiClient::new(url.clone(), "sess", WS));
        t.open_settings_page(SettingsPage::Tokens, window, cx);
        let key = crate::services::api_admin::ApiTokenInfo {
            id: Uuid::from_u128(3),
            name: "Coding agent".into(),
            agent: true,
            scopes: "read write comment".into(),
            owner: "Coding agent".into(),
            agent_id: Some(agent),
            agent_name: Some("Coding agent".into()),
            created_at: 0,
            last_used_at: None,
        };
        let seq = t.settings.tokens.begin();
        t.settings.tokens.finish(seq, Ok(vec![key]));
    });
    click(&view, vcx, "agent-rename-0");
    view.update(vcx, |t, cx| {
        assert_eq!(t.settings.dialog, Some(Dialog::RenameAgent { agent }));
        let input = t.settings.name.input.clone();
        assert_eq!(input.read(cx).text(), "Coding agent");
        input.update(cx, |i, cx| i.set_text("AwMesh", cx));
    });
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "the rename", |t| t.settings.dialog.is_none());
    let sent = server.lock().unwrap().seen[0].clone();
    assert_eq!(
        sent,
        format!("PATCH /workspaces/{WS}/agents/{agent} {{\"name\":\"AwMesh\"}}")
    );
    view.read_with(vcx, |t, _| {
        let key = &t.settings.tokens.items[0];
        assert_eq!(key.agent_name.as_deref(), Some("AwMesh"));
        assert_eq!(key.name, "Coding agent", "the key keeps its name");
    });
}
