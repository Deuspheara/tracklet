//! The Connections page with the keyboard and assistive technology: each button says which
//! service it is about and how it stands, Tab reaches every one and Enter opens it, and someone
//! who is not an admin gets no tool buttons.
use super::popover_tests::{boot_scene, serial, settle};
use super::*;
use crate::data::SettingsPage;
use gpui::{Entity, KeyDownEvent, KeyUpEvent, Keystroke};
use ui::a11y::controls;

/// The hub with made-up connectors, webhooks and authorized apps.
fn open_hub(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) {
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Connections, window, cx);
        t.connections_capture(None);
        t.webhooks_capture(None, window, cx);
        t.connected_apps_capture(None);
        cx.notify();
    });
    settle(view, vcx, false);
}

fn names(vcx: &mut VisualTestContext) -> Vec<String> {
    vcx.update(|window, _| {
        controls(window)
            .iter()
            .filter_map(|c| c.label().map(String::from))
            .collect()
    })
}

fn focused(vcx: &mut VisualTestContext) -> Option<String> {
    vcx.update(|window, _| {
        controls(window)
            .iter()
            .find(|c| c.focused() == Some(true))
            .and_then(|c| c.label().map(String::from))
    })
}

/// Tab until the control named `name` has the focus.
fn tab_to(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, name: &str) {
    for _ in 0..200 {
        vcx.simulate_keystrokes("tab");
        settle(view, vcx, false);
        if focused(vcx).as_deref() == Some(name) {
            return;
        }
    }
    panic!("Tab never reaches {name:?}");
}

/// A key going down and up: a control activates when it is let go.
fn press(vcx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).expect("a key");
    vcx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke });
}

const ADMIN: [&str; 5] = [
    "View, GitHub, Not set up on this server",
    "Manage, Webhooks, Connected",
    "Connect, Your agents",
    "Manage, Flows, Connected",
    "Manage, Desk assistant, Connected",
];

#[gpui::test]
fn each_line_button_names_its_service_and_answers_the_keyboard(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1100., 900.));
    open_hub(&view, vcx);
    let all = names(vcx);
    for name in ADMIN {
        assert!(all.iter().any(|n| n == name), "{name:?} in {all:#?}");
        tab_to(&view, vcx, name);
    }
    tab_to(&view, vcx, ADMIN[0]);
    press(vcx, "enter");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.settings.connections.open.as_deref(), Some("github"))
    });
    // The connector's screen keeps the way to GitHub's own page, and the way back.
    view.update(vcx, |t, cx| {
        t.connections_capture(Some("connections-github"));
        cx.notify();
    });
    settle(&view, vcx, false);
    let all = names(vcx);
    assert!(all.iter().any(|n| n == "More GitHub settings"), "{all:#?}");
    let back = crate::i18n::t(crate::i18n::MAC_INTEGRATIONS_ALL_CONNECTIONS);
    tab_to(&view, vcx, back);
    press(vcx, "enter");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert!(t.settings.connections.open.is_none()));
    assert!(!names(vcx).iter().any(|n| n.contains("Stand-in")));
}

#[gpui::test]
fn unknown_webhooks_are_not_offered_as_none(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (900., 700.));
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Connections, window, cx);
        cx.notify();
    });
    settle(&view, vcx, false);
    let all = names(vcx);
    assert!(all.iter().any(|n| n == "Manage, Webhooks"), "{all:#?}");
}

#[gpui::test]
fn a_member_gets_no_tool_buttons(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1100., 900.));
    let demote = view.read_with(vcx, |t, _| {
        let me = t.me;
        t.sync.read(|c| {
            c.pool
                .all(ModelKind::Membership)
                .filter(|r| r.id_field("user_id") == Some(me) && r.id_field("team_id").is_none())
                .map(|r| {
                    let row = Membership {
                        id: r.id,
                        user_id: me,
                        team_id: None,
                        role: ROLE_MEMBER,
                    };
                    protocol::Op::Update {
                        model: ModelKind::Membership,
                        id: row.id,
                        fields: row.to_fields(),
                    }
                })
                .collect::<Vec<_>>()
        })
    });
    assert!(!demote.is_empty());
    view.update(vcx, |t, cx| t.mutate(demote, cx));
    open_hub(&view, vcx);
    view.update(vcx, |t, cx| t.open_connector("github".into(), cx));
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert!(t.settings_my_role() < ROLE_ADMIN));
    let all = names(vcx);
    assert!(all.iter().any(|n| n == "Connect, Your agents"), "{all:#?}");
    assert!(
        all.iter().any(|n| n == "Manage, Flows, Connected"),
        "{all:#?}"
    );
    assert!(!all.iter().any(|n| n == "More GitHub settings"), "{all:#?}");
    for tool in ["GitHub", "Webhooks"] {
        assert!(
            !all.iter()
                .any(|n| n.ends_with(tool) || n.contains(&format!(", {tool}"))),
            "{all:#?}"
        );
    }
}
