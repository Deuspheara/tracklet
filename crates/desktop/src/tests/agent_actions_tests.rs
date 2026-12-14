//! The agent actions page with real clicks and keys against a stand-in server: deciding with
//! and without a batch, undo, starting, opening and stopping a run, and the admin's rules and
//! limits.
use super::github_tests::wait;
use super::sidebar_click_tests::click;
use super::*;
use crate::data::SettingsPage;
use crate::screens::settings::Dialog;
use serde_json::{Value as J, json};
use std::sync::{Arc, Mutex};

const WS: Uuid = Uuid::from_u128(1);
const RUN: Uuid = Uuid::from_u128(7);
const CALL: Uuid = Uuid::from_u128(8);

/// What the stand-in server holds, and the requests it saw (`METHOD path body`).
struct Server {
    /// Approvals waiting, by number.
    waiting: Vec<u128>,
    run: &'static str,
    undone: bool,
    enabled: bool,
    access: String,
    unasked: bool,
    money: Option<i64>,
    seen: Vec<String>,
}

impl Default for Server {
    fn default() -> Self {
        Server {
            waiting: vec![21, 22, 23],
            run: "waiting",
            undone: false,
            enabled: true,
            access: "github_teams".into(),
            unasked: false,
            money: None,
            seen: vec![],
        }
    }
}

impl Server {
    fn overview(&self) -> J {
        let approvals: Vec<J> = self
            .waiting
            .iter()
            .map(|n| {
                json!({
                    "id": Uuid::from_u128(*n), "why": "limit", "summary": "Link it",
                    "effect": "write", "run_id": RUN, "requested_for": Uuid::from_u128(99),
                    "requested_name": "Grace", "expires_at": 9_000_000_000_000_i64,
                    "hidden": false,
                })
            })
            .collect();
        json!({
            "settings": {
                "enabled": self.enabled, "confirm_writes": false, "batch": 50,
                "pull_request_access": self.access,
                "link_without_approval": self.unasked,
                "limits": [{
                    "key": "run_cost_cents", "value": self.money.unwrap_or(200),
                    "own": self.money, "default": 200, "min": 1, "max": 200,
                }],
            },
            "runs_unavailable": null,
            "approvals": approvals,
            "calls": [{
                "id": CALL, "tool": "link_pr_to_issue",
                "status": if self.undone { "undone" } else { "done" },
                "summary": "Linked it", "problem": null,
                "on_behalf_of": Uuid::from_u128(99), "on_behalf_name": "Grace",
                "can_undo": !self.undone, "created_at": 1,
            }],
            "runs": [{
                "id": RUN, "prompt": "Link them", "status": self.run, "summary": null,
                "problem": null, "stopped_by": null, "cost_credits": 0, "created_at": 1,
            }],
        })
    }

    fn answer(&mut self, method: &str, path: &str, body: &str) -> J {
        let root = format!("/workspaces/{WS}/ai");
        let tail = path.strip_prefix(&root).unwrap_or(path);
        let sent: J = serde_json::from_str(body).unwrap_or_default();
        match method {
            "GET" if tail.is_empty() => self.overview(),
            "GET" => json!({
                "id": RUN, "status": self.run, "model": "m", "turns": 1, "tokens": 5,
                "cost_credits": 0, "working_ms": 0,
                "limits": {"run_turns": 20, "run_tokens": 9, "run_cost_cents": 200,
                           "run_minutes": 15},
                "said": [{"role": "user", "text": "Link them"}],
            }),
            "POST" if tail.starts_with("/approvals/") => {
                self.waiting
                    .retain(|n| !tail.ends_with(&Uuid::from_u128(*n).to_string()));
                json!({"decided": "taken"})
            }
            "POST" if tail.ends_with("/undo") => {
                self.undone = true;
                json!({"undone": true})
            }
            "POST" if tail.ends_with("/cancel") => {
                self.run = "cancelled";
                json!({"cancelled": true})
            }
            "PUT" => {
                self.enabled = sent["enabled"].as_bool().unwrap();
                if let Some(access) = sent["pull_request_access"].as_str() {
                    self.access = access.into();
                }
                if let Some(on) = sent["link_without_approval"].as_bool() {
                    self.unasked = on;
                }
                if let Some(money) = sent["limits"].get("run_cost_cents") {
                    self.money = money.as_i64();
                }
                json!({"saved": true})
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

#[gpui::test]
fn agent_actions_are_decided_and_ruled_from_their_page(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    // Tall enough for the whole page: clicks only reach what is on screen.
    vcx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(2400.)));
    let (url, server) = stand_in();
    view.update_in(vcx, |t, window, cx| {
        t.settings.remote_enabled = true;
        t.settings.agents.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
        t.open_settings_page(SettingsPage::AgentActions, window, cx);
    });
    wait(&view, vcx, "the page", |t| {
        t.settings.agents.current().is_some()
    });
    let waiting = |t: &Tracklet| t.settings.agents.current().map_or(0, |o| o.approvals.len());
    let idle = |t: &Tracklet| t.settings.agents.pending.is_empty();

    // Approve one, approve the next with a batch, refuse the last.
    click(&view, vcx, "agent-approve-0");
    wait(&view, vcx, "one fewer", |t| waiting(t) == 2 && idle(t));
    click(&view, vcx, "agent-batch-0");
    wait(&view, vcx, "one left", |t| waiting(t) == 1 && idle(t));
    click(&view, vcx, "agent-reject-0");
    wait(&view, vcx, "nothing waits", |t| waiting(t) == 0 && idle(t));

    click(&view, vcx, "agent-undo-0");
    wait(&view, vcx, "undone", |t| {
        let calls = t.settings.agents.current().map(|o| &o.calls);
        calls.is_some_and(|c| !c[0].can_undo)
    });

    // Ask for something: the field empties once the server has it.
    click(&view, vcx, "agent-prompt");
    vcx.simulate_input("Link pull request 2");
    click(&view, vcx, "agent-start");
    wait(&view, vcx, "the run asked for", |t| {
        !t.settings.agents.starting
    });
    view.read_with(vcx, |t, cx| {
        assert_eq!(t.settings.agent_prompt.input.read(cx).text(), "");
    });

    click(&view, vcx, "agent-run-0");
    wait(&view, vcx, "what it said", |t| {
        t.settings
            .agents
            .detail
            .items
            .first()
            .is_some_and(|d| d.said.len() == 1)
    });
    click(&view, vcx, "agent-stop-0");
    wait(&view, vcx, "the run stopped", |t| {
        !t.settings.agents.moving() && idle(t)
    });

    // The rules.
    click(&view, vcx, "agent-unasked");
    wait(&view, vcx, "links go ahead", |_| {
        server.lock().unwrap().unasked
    });
    click(&view, vcx, "agent-enabled");
    wait(&view, vcx, "agents off", |_| {
        !server.lock().unwrap().enabled
    });
    click(&view, vcx, "agent-pull-access");
    vcx.simulate_keystrokes("end enter");
    wait(&view, vcx, "admins only", |_| {
        server.lock().unwrap().access == "admins"
    });

    // A limit beyond the server's maximum is said, not sent.
    click(&view, vcx, "agent-limit-run_cost_cents");
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.settings.dialog,
            Some(Dialog::AgentLimit("run_cost_cents"))
        );
    });
    vcx.simulate_keystrokes("cmd-a");
    vcx.simulate_input("900");
    click(&view, vcx, "dlg-ok");
    view.read_with(vcx, |t, _| {
        let why = t.settings.error.as_deref();
        assert_eq!(why, Some("From 1 credit to 200 credits on this server."));
        assert!(t.settings.dialog.is_some());
    });
    click(&view, vcx, "agent-limit-field");
    vcx.simulate_keystrokes("cmd-a");
    vcx.simulate_input("50");
    vcx.simulate_keystrokes("enter");
    wait(&view, vcx, "fifty credits", |t| {
        t.settings.dialog.is_none() && server.lock().unwrap().money == Some(50)
    });
    wait(&view, vcx, "the limit shown", |t| {
        let rules = t.settings.agents.current().map(|o| &o.rules);
        rules.and_then(|r| r.limit("run_cost_cents")).map(|l| l.own) == Some(Some(50))
    });
    click(&view, vcx, "agent-limit-run_cost_cents");
    click(&view, vcx, "agent-limit-reset");
    wait(&view, vcx, "the default again", |_| {
        server.lock().unwrap().money.is_none()
    });
    // The page reads itself again once the change is answered: wait for that look, so that no
    // request is left on its way when the page is left.
    wait(&view, vcx, "the look after it", |_| {
        let seen = server.lock().unwrap().seen.clone();
        let saved = seen.iter().rposition(|r| r.starts_with("PUT "));
        saved.is_some_and(|i| seen[i..].iter().any(|r| r.starts_with("GET ")))
    });

    let seen = server.lock().unwrap().seen.clone();
    let root = format!("/workspaces/{WS}/ai");
    let approval = |n: u128| format!("POST {root}/approvals/{}", Uuid::from_u128(n));
    for wanted in [
        format!("{} {{\"approve\":true}}", approval(21)),
        format!("{} {{\"approve\":true,\"batch\":10}}", approval(22)),
        format!("{} {{\"approve\":false}}", approval(23)),
        format!("POST {root}/calls/{CALL}/undo "),
        format!("POST {root}/runs {{\"prompt\":\"Link pull request 2\"}}"),
        format!("GET {root}/runs/{RUN} "),
        format!("POST {root}/runs/{RUN}/cancel "),
    ] {
        assert!(seen.iter().any(|r| r == &wanted), "{wanted}: {seen:#?}");
    }

    // Leaving stops the looking again.
    view.update_in(vcx, |t, window, cx| t.go_back(window, cx));
    vcx.run_until_parked();
    // A request sent before leaving may still be on its way.
    std::thread::sleep(std::time::Duration::from_millis(250));
    vcx.run_until_parked();
    let before = server.lock().unwrap().seen.len();
    vcx.executor()
        .advance_clock(std::time::Duration::from_secs(60));
    vcx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(server.lock().unwrap().seen.len(), before);
}
