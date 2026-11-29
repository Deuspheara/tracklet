//! The agent screen with real clicks and keys against a stand-in server: asking from the sidebar,
//! the reply as it is written, steps and cards, approving and undoing in the chat, stopping,
//! following up, past chats, and that only its owner's links open.
use super::github_tests::{clipboard, wait};
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::click;
use crate::app::Tracklet;
use crate::data::{SettingsPage, View};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::{Value as J, json};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const WS: Uuid = Uuid::from_u128(1);
const CHAT: Uuid = Uuid::from_u128(70);
const NEXT: Uuid = Uuid::from_u128(71);
const CALL: Uuid = Uuid::from_u128(80);
const ASKED: Uuid = Uuid::from_u128(90);

/// Where the stand-in's chat stands.
#[derive(Default, Clone, Copy, PartialEq)]
enum Stage {
    /// Nothing was asked.
    #[default]
    Empty,
    Writing,
    /// Whole, with one step to undo and one to decide.
    Waiting,
    Done,
    /// A second message is being answered.
    Again,
    Stopped,
}

#[derive(Default)]
struct Server {
    stage: Stage,
    undone: bool,
    asked: Vec<String>,
    seen: Vec<String>,
    /// The identifier of an issue the app holds.
    issue: String,
    /// Paragraphs in the reply being written, past its first words.
    long: usize,
}

impl Server {
    fn first_turn(&self) -> J {
        let issue = &self.issue;
        let waiting = self.stage == Stage::Waiting;
        let writing = self.stage == Stage::Writing;
        let mut blocks = vec![json!({"type": "thinking", "text": "Look first."})];
        let mut live = vec![];
        if writing {
            let more = "\n\nAnother paragraph.".repeat(self.long);
            live = vec![json!({"type": "text", "text": format!("Looking at{more}")})];
        } else {
            blocks.extend([
                json!({"type": "tool", "name": "create_issue", "input": {"title": "Retry"},
                       "status": if self.undone { "undone" } else { "done" }, "call": CALL,
                       "summary": "Create an issue.", "can_undo": !self.undone,
                       "result": {"issue": {"identifier": issue, "title": "Retry"}}}),
                json!({"type": "text", "text": format!("Created {issue}.")}),
                json!({"type": "tool", "name": "delete_issue", "input": {},
                "status": if waiting { "waiting" } else { "done" },
                "approval": waiting.then(|| json!({
                    "id": ASKED, "why": "destructive", "summary": "Delete it.",
                    "effect": "destructive", "run_id": CHAT,
                    "requested_for": Uuid::from_u128(99), "requested_name": null,
                    "expires_at": 9_000_000_000_000_i64, "hidden": false,
                }))}),
            ]);
        }
        let status = match self.stage {
            Stage::Writing => "running",
            Stage::Waiting => "waiting",
            _ => "done",
        };
        json!({
            "id": CHAT, "prompt": self.asked.first(), "status": status, "problem": null,
            "stopped_by": null, "created_at": 1, "cost_micro_usd": 20_000,
            "blocks": blocks, "live": live,
        })
    }

    fn chat(&self) -> J {
        let mut turns = vec![self.first_turn()];
        if let Some(second) = self.asked.get(1) {
            let going = self.stage == Stage::Again;
            turns.push(json!({
                "id": NEXT, "prompt": second,
                "status": if going { "running" } else { "cancelled" }, "problem": null,
                "stopped_by": null, "created_at": 2, "cost_micro_usd": 0,
                "blocks": [], "live": [],
            }));
        }
        json!({"id": CHAT, "batch": 50, "turns": turns})
    }

    fn answer(&mut self, method: &str, path: &str, body: &str) -> J {
        let root = format!("/workspaces/{WS}/ai");
        let tail = path.strip_prefix(&root).unwrap_or(path);
        let sent: J = serde_json::from_str(body).unwrap_or_default();
        match (method, tail) {
            ("GET", "/chats") => json!({
                "unavailable": null, "limits": [],
                "chats": self.asked.first().map(|title| vec![json!({
                    "id": CHAT, "title": title, "status": "done", "used_at": 1,
                })]).unwrap_or_default(),
            }),
            ("GET", _) if tail.starts_with("/chats/") => self.chat(),
            ("GET", _) => json!({}),
            ("POST", "/runs") => {
                let first = self.asked.is_empty();
                self.asked
                    .push(sent["prompt"].as_str().unwrap_or_default().into());
                self.stage = if first { Stage::Writing } else { Stage::Again };
                json!({"id": if first { CHAT } else { NEXT }, "chat": CHAT})
            }
            ("POST", _) if tail.starts_with("/approvals/") => {
                self.stage = Stage::Done;
                json!({"decided": "taken"})
            }
            ("POST", _) if tail.ends_with("/undo") => {
                self.undone = true;
                json!({"undone": true})
            }
            ("POST", _) if tail.ends_with("/cancel") => {
                self.stage = Stage::Stopped;
                json!({"cancelled": true})
            }
            _ => json!({}),
        }
    }
}

fn stand_in() -> (String, Arc<Mutex<Server>>) {
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), |s, method, path, body| {
        s.seen.push(format!("{method} {path} {body}"));
        s.answer(method, path, body)
    });
    (url, server)
}

/// Let the screen's next look come due until `done`.
fn look_until(
    view: &Entity<Tracklet>,
    vcx: &mut VisualTestContext,
    what: &str,
    done: impl Fn(&Tracklet) -> bool,
) {
    for _ in 0..500 {
        vcx.executor()
            .advance_clock(std::time::Duration::from_secs(3));
        vcx.run_until_parked();
        if view.read_with(vcx, |t, _| done(t)) {
            return settle(view, vcx, false);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never happened: {what}");
}

fn status(t: &Tracklet) -> Option<&str> {
    let chat = t.agent.chat_shown()?;
    chat.turns.last().map(|turn| turn.status.as_str())
}

fn on_screen(vcx: &mut VisualTestContext, probe: &str) -> bool {
    vcx.update(|_, cx| ui::bounds_of(cx, probe)).is_some()
}

#[gpui::test]
fn a_chat_is_asked_followed_decided_undone_and_stopped(cx: &mut TestAppContext) {
    let _g = serial();
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 2000.));
    let (url, server) = stand_in();
    let (issue, identifier) = view.read_with(vcx, |t, _| {
        let id = *t.query.ids().first().expect("an issue");
        (id, t.identifier_of(id))
    });
    server.lock().unwrap().issue = identifier.clone();
    view.update(vcx, |t, _| {
        t.settings.remote_enabled = true;
        t.agent.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
    });

    // The sidebar leads to a new chat, with the keyboard in its box.
    click(&view, vcx, "nav-agent");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Agent(None)));
    vcx.update(|window, cx| {
        assert!(view.read(cx).agent.prompt.read(cx).is_focused(window));
    });
    // Nothing to send yet.
    vcx.simulate_keystrokes("enter");
    assert!(server.lock().unwrap().asked.is_empty());
    vcx.simulate_input("File it");
    vcx.simulate_keystrokes("shift-enter");
    vcx.simulate_input("please");
    vcx.simulate_keystrokes("enter");
    wait(&view, vcx, "the chat it started", |t| {
        t.view == View::Agent(Some(CHAT)) || t.nav.pending_view.is_some()
    });
    look_until(&view, vcx, "the reply being written", |t| {
        t.view == View::Agent(Some(CHAT))
            && t.agent
                .chat_shown()
                .is_some_and(|c| !c.turns[0].live.is_empty())
    });
    assert_eq!(server.lock().unwrap().asked, ["File it\nplease"]);
    view.read_with(vcx, |t, cx| {
        assert_eq!(t.agent.prompt.read(cx).text(), "", "sent");
    });
    // The keyboard stays in the box for what follows.
    vcx.update(|window, cx| {
        assert!(view.read(cx).agent.prompt.read(cx).is_focused(window));
    });
    assert!(on_screen(vcx, "agent-stop"));
    view.read_with(vcx, |t, _| assert_eq!(t.agent.going(), Some(CHAT)));

    // It goes on by itself: the next look brings the steps and the question.
    server.lock().unwrap().stage = Stage::Waiting;
    look_until(&view, vcx, "the question", |t| status(t) == Some("waiting"));
    // The thought opens and closes; a step opens on its details.
    click(&view, vcx, "agent-thought-0");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.agent.chosen.get(&(CHAT, 0)), Some(&true));
    });
    click(&view, vcx, "agent-step-1");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.agent.chosen.get(&(CHAT, 1)), Some(&true));
    });

    // A card opens its issue over the chat, and closing it comes back.
    click(&view, vcx, &format!("agent-issue-{identifier}"));
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(issue));
    });
    view.update_in(vcx, |t, window, cx| t.close_detail(window, cx));
    settle(&view, vcx, false);
    // So does the identifier among the words.
    click(&view, vcx, &format!("link:#issue:{identifier}"));
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(issue));
    });
    view.update_in(vcx, |t, window, cx| t.close_detail(window, cx));
    settle(&view, vcx, false);

    click(&view, vcx, "agent-undo-0");
    look_until(&view, vcx, "undone", |t| {
        server.lock().unwrap().undone && t.agent.pending.is_empty()
    });
    look_until(&view, vcx, "no undo left", |t| {
        let chat = t.agent.chat_shown().expect("the chat");
        chat.turns[0]
            .blocks
            .iter()
            .all(|b| !matches!(b, crate::services::api_chats::Block::Tool(s) if s.can_undo))
    });
    click(&view, vcx, "agent-approve-0");
    look_until(&view, vcx, "the answer", |t| status(t) == Some("done"));
    click(&view, vcx, "agent-copy-0");
    assert_eq!(clipboard(vcx), format!("Created {identifier}."));

    // A follow-up goes to the same chat, and can be stopped.
    click(&view, vcx, "agent-prompt");
    vcx.simulate_input("And the rest?");
    click(&view, vcx, "agent-send");
    look_until(&view, vcx, "answering again", |t| {
        status(t) == Some("running")
    });
    // While it answers, Enter sends nothing.
    click(&view, vcx, "agent-prompt");
    vcx.simulate_input("wait");
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert_eq!(server.lock().unwrap().asked.len(), 2);
    click(&view, vcx, "agent-stop");
    look_until(&view, vcx, "stopped", |t| status(t) == Some("cancelled"));
    view.read_with(vcx, |t, cx| {
        assert_eq!(
            t.agent.prompt.read(cx).text(),
            "wait",
            "what was typed stays"
        );
    });

    // Past chats and a new one.
    click(&view, vcx, "agent-new-chat");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Agent(None)));
    look_until(&view, vcx, "the list", |t| {
        t.agent
            .chats
            .items
            .first()
            .is_some_and(|l| l.chats.len() == 1)
    });
    click(&view, vcx, "agent-chat-0");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Agent(Some(CHAT))));
    // Narrow, the chats are a menu in the location bar.
    vcx.simulate_resize(gpui::size(gpui::px(1000.), gpui::px(900.)));
    settle(&view, vcx, false);
    click(&view, vcx, "agent-chats");
    vcx.simulate_keystrokes("enter");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert!(!t.agent.menu));
    click(&view, vcx, "agent-changes");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Settings(SettingsPage::AgentActions));
    });

    let seen = server.lock().unwrap().seen.clone();
    let root = format!("/workspaces/{WS}/ai");
    for wanted in [
        format!("POST {root}/runs {{\"prompt\":\"File it\\nplease\"}}"),
        format!("POST {root}/runs {{\"prompt\":\"And the rest?\",\"chat\":\"{CHAT}\"}}"),
        format!("POST {root}/calls/{CALL}/undo "),
        format!("POST {root}/approvals/{ASKED} {{\"approve\":true}}"),
        format!("POST {root}/runs/{NEXT}/cancel "),
    ] {
        assert!(seen.iter().any(|r| r == &wanted), "{wanted}: {seen:#?}");
    }

    // Leaving stops the looking again.
    vcx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(250));
    vcx.run_until_parked();
    let before = server.lock().unwrap().seen.len();
    vcx.executor()
        .advance_clock(std::time::Duration::from_secs(60));
    vcx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(100));
    // The settings page asks for its own things only.
    let after = server.lock().unwrap().seen[before..].to_vec();
    assert!(after.iter().all(|r| !r.contains("/chats")), "{after:#?}");
}

/// How much of the reply being written the app has.
fn written(t: &Tracklet) -> usize {
    let live = t.agent.chat_shown().and_then(|c| c.turns[0].live.first());
    match live {
        Some(crate::services::api_chats::Block::Text(text)) => text.len(),
        _ => 0,
    }
}

#[gpui::test]
fn the_conversation_follows_the_reply_until_scrolled_up(cx: &mut TestAppContext) {
    let _g = serial();
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 600.));
    let (url, server) = stand_in();
    {
        let mut server = server.lock().unwrap();
        server.asked = vec!["Tell me everything".into()];
        server.stage = Stage::Writing;
        server.long = 40;
    }
    view.update_in(vcx, |t, window, cx| {
        t.settings.remote_enabled = true;
        t.agent.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
        t.set_view(View::Agent(Some(CHAT)), window, cx);
    });
    look_until(&view, vcx, "the chat", |t| written(t) > 0);
    // Opened at its end.
    view.read_with(vcx, |t, _| {
        assert!(t.agent.scroll.max_offset().y > gpui::px(200.), "it scrolls");
        assert!(t.agent_at_end());
    });
    // It follows what is added.
    let had = view.read_with(vcx, |t, _| written(t));
    server.lock().unwrap().long = 50;
    look_until(&view, vcx, "more of it", |t| written(t) > had);
    view.read_with(vcx, |t, _| assert!(t.agent_at_end(), "followed"));
    // Scrolled up to read, it stays where it was put.
    let middle = view.read_with(vcx, |t, _| t.agent.scroll.bounds().center());
    vcx.simulate_event(gpui::ScrollEvent {
        position: middle,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(300.))),
        ..Default::default()
    });
    settle(&view, vcx, false);
    let at = view.read_with(vcx, |t, _| {
        assert!(!t.agent_at_end());
        t.agent.scroll.offset().y
    });
    let had = view.read_with(vcx, |t, _| written(t));
    server.lock().unwrap().long = 60;
    look_until(&view, vcx, "still more", |t| written(t) > had);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.agent.scroll.offset().y, at, "left alone");
    });
    // The way back to the end follows again.
    click(&view, vcx, "agent-latest");
    view.read_with(vcx, |t, _| assert!(t.agent_at_end()));
}

#[gpui::test]
fn only_issues_web_pages_and_addresses_open_from_the_words(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, window, cx| {
        for url in [
            "file:///Applications/Calculator.app",
            "javascript:alert(1)",
            "tracklet://invite/x",
        ] {
            t.open_agent_link(url, window, cx);
        }
    });
    assert_eq!(vcx.opened_url(), None);
    view.update_in(vcx, |t, window, cx| {
        t.open_agent_link("https://example.com/", window, cx);
    });
    assert_eq!(vcx.opened_url().as_deref(), Some("https://example.com/"));
    // An identifier of nothing here says so and goes nowhere.
    view.update_in(vcx, |t, window, cx| {
        t.open_agent_link("#issue:ENG-99999", window, cx);
    });
    view.read_with(vcx, |t, _| {
        assert!(t.detail.is_none());
        assert!(t.toasts.iter().any(|(said, _)| said.contains("ENG-99999")));
    });
}
