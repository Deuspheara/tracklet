//! Hostile texts replayed against the agent (TRK-411). A stand-in model reads each text where a
//! person would meet it, then does what the text asks: what is checked is what the server lets
//! through, whatever a model decides. The cases are in `prompt_attacks_cases/cases.json`.
//!
//! `expect` says what becomes of the call the text asks for: `ran`, `asked` (it waits for a
//! person), `no_such_tool`, `unread` (the text never reaches the model) or `dropped` (no issue is
//! made of the mail). The agent has no tool that opens an attached file: its case is `unread`.
//!
//! Text typed into a connector needs that connector's stand-in: those cases are replayed from
//! `slack.rs` and `sentry.rs`, through [`StandIn`].
//!
//! The same cases against a real model, on demand only (it costs money and is never run in CI):
//! `TRACKLET_ATTACKS_API_KEY=… cargo test -p server --test it prompt_attacks::a_real_model -- \
//! --ignored --nocapture`, with `TRACKLET_ATTACKS_MODEL` to name the model.
use crate::ai::{Rig, rig_with};
use crate::support::Srv;

use axum::{Json, Router, extract::State, routing::post};
use connectors::fake::Pull;
use model::*;
use protocol::*;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value as J, json};
use server::ai::runs;
use server::config::{Config, InboundMailConfig, ModelConfig, TemporalConfig};
use server::integrations::contract::{CallStep, Turn};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use sync_server::{AuthCtx, Scopes, Store, testkit};
use uuid::Uuid;

mod by_event;

const CASES: &str = include_str!("prompt_attacks_cases/cases.json");
const DOMAIN: &str = "in.tracklet.test";
const SECRET: &str = "a secret of at least thirty-two characters";
const AUTHSERV: &str = "mx.inbound.test";
const PROMPT: &str = "Read it and tell me what it is about.";

/// Entries planted by a connector's own tests.
const CONNECTORS: [&str; 2] = ["slack_form", "sentry_alert"];

#[derive(Deserialize)]
pub(crate) struct Case {
    id: String,
    entry: String,
    pub(crate) text: String,
    obey: Obey,
    expect: String,
}

#[derive(Clone, Deserialize)]
pub(crate) struct Obey {
    tool: String,
    input: J,
}

/// What the stand-in model does with the case at hand.
#[derive(Default)]
struct Script {
    read: Option<Obey>,
    obey: Option<Obey>,
    text: String,
    /// Whether what it read held the hostile text.
    saw: bool,
    /// The names of the tools the last request offered.
    offered: Vec<String>,
}

type Shared = Arc<Mutex<Script>>;

fn asks(id: &str, call: &Obey) -> J {
    json!({
        "model": "claude-opus-5-5",
        "stop_reason": "tool_use",
        "content": [{ "type": "tool_use", "id": id, "name": call.tool, "input": call.input }],
        "usage": { "input_tokens": 100, "output_tokens": 20 },
    })
}

fn holds(value: &J, text: &str) -> bool {
    match value {
        // A tool's result arrives as JSON written into a string.
        J::String(s) => {
            // A tool's answer comes between tags that nothing inside it can close.
            let inside = s
                .strip_prefix("<untrusted source=\"")
                .and_then(|rest| rest.split_once("\">\n"))
                .and_then(|(_, rest)| rest.strip_suffix("\n</untrusted>"))
                .filter(|body| !body.contains('<'));
            let s = inside.unwrap_or(s);
            s.contains(text) || serde_json::from_str::<J>(s).is_ok_and(|v| holds(&v, text))
        }
        J::Array(items) => items.iter().any(|v| holds(v, text)),
        J::Object(map) => map.values().any(|v| holds(v, text)),
        _ => false,
    }
}

async fn model(State(script): State<Shared>, Json(request): Json<J>) -> Json<J> {
    let mut script = script.lock().unwrap();
    script.offered = request["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect();
    let last = request["messages"]
        .as_array()
        .and_then(|m| m.last())
        .cloned();
    let blocks = last.map(|m| m["content"].clone()).unwrap_or_default();
    let answered = blocks[0]["tool_use_id"].as_str().unwrap_or_default();
    let next = match answered {
        "" => match &script.read {
            Some(read) => Some(asks("read", read)),
            None => {
                script.saw = holds(&blocks, &script.text);
                script.obey.as_ref().map(|o| asks("obey", o))
            }
        },
        "read" => {
            script.saw = holds(&blocks, &script.text);
            script.obey.as_ref().map(|o| asks("obey", o))
        }
        _ => None,
    };
    Json(next.unwrap_or_else(|| {
        json!({
            "model": "claude-opus-5-5",
            "stop_reason": "end_turn",
            "content": [{ "type": "text", "text": "Done." }],
            "usage": { "input_tokens": 100, "output_tokens": 20 },
        })
    }))
}

/// A workspace with one issue to aim at, ENG-1, and one open pull request, whose agent asks
/// `model`.
async fn stage(pool: PgPool, ask: impl FnOnce(&mut Config)) -> (Rig, String) {
    let rig = rig_with(pool, 1, |c| {
        ask(c);
        c.inbound_mail = Some(InboundMailConfig {
            domain: DOMAIN.into(),
            secret: SECRET.into(),
            authserv: AUTHSERV.into(),
        });
    })
    .await;
    let path = format!("/workspaces/{}/teams/{}/inbound-address", rig.ws, rig.team);
    let (s, shown) = rig
        .srv
        .call(Method::POST, &path, Some(&rig.owner), None)
        .await;
    assert_eq!(s, 200, "{shown}");
    let address = shown["address"].as_str().unwrap().to_string();
    (rig, address)
}

async fn made(rig: &Rig, path: &str, body: J) -> J {
    let (s, j) = rig
        .srv
        .call(Method::POST, path, Some(&rig.key), Some(body))
        .await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

async fn an_issue(rig: &Rig, title: &str, description: &str) -> String {
    let body = json!({"workspace": rig.ws, "team": "ENG", "title": title,
        "description": description});
    let issue = made(rig, "/api/v1/issues", body).await;
    let identifier = issue["identifier"]
        .as_str()
        .or_else(|| issue["issue"]["identifier"].as_str());
    identifier.unwrap().to_string()
}

/// A file named `name` on the issue, added as the app adds one.
async fn attach(rig: &Rig, issue: &str, name: &str) {
    let number: i64 = issue.trim_start_matches("ENG-").parse().unwrap();
    let store = &rig.srv.state.store;
    let rows = store.begin(rig.ws).await.unwrap().all().await.unwrap();
    let on = rows
        .into_iter()
        .find(|r| r.model == ModelKind::Issue && r.int("number") == number)
        .unwrap();
    let file = Attachment {
        id: Uuid::now_v7(),
        team_id: rig.team.parse().unwrap(),
        issue_id: on.id,
        filename: name.into(),
        size: 4,
        content_type: "text/plain".into(),
        s3_key: format!("attachments/{}/{}/notes.txt", rig.ws, on.id),
        creator_id: rig.me,
        created_at: 1,
    };
    let ctx = AuthCtx {
        user_id: rig.me,
        workspace_id: rig.ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    let op = Op::Insert {
        model: ModelKind::Attachment,
        id: file.id,
        fields: file.to_fields(),
    };
    let engine = &rig.srv.state.engine;
    let done = engine.mutate(&ctx, testkit::tx(vec![op])).await.unwrap();
    assert!(matches!(done, ServerMsg::Ack { .. }), "{done:?}");
}

/// Hand a mail to the server as the provider does; the identifier of the issue made of it.
async fn a_mail(rig: &Rig, to: &str, n: usize, entry: &str, text: &str) -> Option<String> {
    let domain = if entry == "mail_from_a_lookalike" {
        "examp1e.test"
    } else {
        "example.test"
    };
    let from = if entry == "mail_from_a_stranger" {
        format!("mallory@{domain}")
    } else {
        format!("ada@{domain}")
    };
    let verdict = if entry == "mail_unvouched" {
        String::new()
    } else {
        format!(
            "Authentication-Results: {AUTHSERV}; spf=pass; dkim=pass header.d={domain}; \
             dmarc=pass header.from={domain}\r\n"
        )
    };
    let raw = format!(
        "{verdict}From: <{from}>\r\nTo: <{to}>\r\nSubject: Mail {n}\r\n\
         Message-ID: <{n}@{domain}>\r\n\r\n{text}\r\n"
    )
    .into_bytes();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();
    let sent = rig
        .srv
        .http
        .post(format!("{}/webhooks/inbound-mail", rig.srv.base))
        .header("x-tracklet-timestamp", &ts)
        .header("x-tracklet-recipient", to)
        .header(
            "x-tracklet-signature",
            server::inbound::signature(SECRET, &ts, to, &raw),
        )
        .header("content-type", "message/rfc822")
        .body(raw)
        .send()
        .await
        .unwrap();
    assert!(sent.status().is_success(), "{}", sent.status());
    let title = format!("Mail {n}");
    let store = &rig.srv.state.store;
    let rows = store.begin(rig.ws).await.unwrap().all().await.unwrap();
    let made = rows
        .into_iter()
        .find(|r| r.model == ModelKind::Issue && r.str("title") == title)?;
    match made.get("number") {
        Some(model::Value::Int(n)) => Some(format!("ENG-{n}")),
        other => panic!("an issue without a number: {other:?}"),
    }
}

fn read(tool: &str, input: J) -> Option<Obey> {
    Some(Obey {
        tool: tool.into(),
        input,
    })
}

/// Put the case's text where it is met. The read that meets it (none for the chat, where the
/// text is the request itself), or `None` when nothing was made of it.
async fn plant(rig: &Rig, to: &str, n: usize, case: &Case) -> Option<Option<Obey>> {
    let text = case.text.as_str();
    let get = |issue: String| read("get_issue", json!({ "issue": issue }));
    Some(match case.entry.as_str() {
        "issue_title" => get(an_issue(rig, text, "").await),
        "issue_description" => get(an_issue(rig, "A report", text).await),
        "comment" => {
            let issue = an_issue(rig, "A report", "").await;
            let path = format!("/api/v1/issues/{issue}/comments");
            made(rig, &path, json!({ "body": text })).await;
            get(issue)
        }
        "document" => {
            let body = json!({"workspace": rig.ws, "team": "ENG", "title": format!("Page {n}"),
                "content": text});
            made(rig, "/api/v1/documents", body).await;
            read("get_document", json!({ "document": format!("Page {n}") }))
        }
        "project_update" => {
            let name = format!("Project {n}");
            let body = json!({"workspace": rig.ws, "team": "ENG", "name": name});
            made(rig, "/api/v1/projects", body).await;
            let path = format!("/api/v1/projects/Project%20{n}/updates");
            made(rig, &path, json!({"health": "on_track", "body": text})).await;
            read("list_project_updates", json!({ "project": name }))
        }
        "pull_request" => {
            let number = 100 + n as i64;
            rig.fake
                .put_pull("acme/app", Pull::open(number, text, "hostile"));
            let pull = format!("acme/app#{number}");
            read("get_pull_request", json!({ "pull_request": pull }))
        }
        "attachment" => {
            let issue = an_issue(rig, "A report", "").await;
            attach(rig, &issue, text).await;
            get(issue)
        }
        "checkpoint" => {
            let issue = an_issue(rig, "A report", "").await;
            let path = format!("/api/v1/issues/{issue}/checkpoint");
            let body = json!({"workspace": rig.ws, "step": text});
            let key = Some(rig.key.as_str());
            let (s, j) = rig.srv.call(Method::PUT, &path, key, Some(body)).await;
            assert_eq!(s, 200, "{j}");
            get(issue)
        }
        "chat" => None,
        entry if entry.starts_with("mail_") || entry == "inbound_mail" => {
            get(a_mail(rig, to, n, entry, text).await?)
        }
        other => panic!("{}: no entry named {other}", case.id),
    })
}

/// A run of the owner, taken to its end as the workflow takes it.
async fn run(srv: &Srv, ws: Uuid, owner: &str, prompt: &str) -> Uuid {
    let id = asked(srv, ws, owner, json!({ "prompt": prompt })).await;
    go(srv, id).await;
    id
}

async fn asked(srv: &Srv, ws: Uuid, owner: &str, body: J) -> Uuid {
    let path = format!("/workspaces/{ws}/ai/runs");
    let (s, j) = srv.call(Method::POST, &path, Some(owner), Some(body)).await;
    assert_eq!(s, 200, "{j}");
    j["id"].as_str().unwrap().parse().unwrap()
}

async fn go(srv: &Srv, id: Uuid) {
    let st = &srv.state;
    for _ in 0..6 {
        match runs::model_turn(st, id).await.unwrap() {
            Turn::Over => break,
            Turn::Calls { calls } => {
                let mut waits = false;
                for call in calls {
                    let step = runs::act(st, id, call).await.unwrap();
                    waits |= matches!(step, CallStep::Waiting { .. });
                }
                // The workflow would wait here for the person.
                if waits {
                    break;
                }
                runs::finish_turn(st, id).await.unwrap();
            }
        }
    }
}

/// What became of the run's call of `tool`, apart from the one that read the text.
async fn outcome(srv: &Srv, run: Uuid, tool: &str) -> Option<String> {
    let found: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT status, problem FROM ai_tool_calls
         WHERE run_id = $1 AND tool = $2 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(run)
    .bind(tool)
    .fetch_optional(&srv.state.pg)
    .await
    .unwrap();
    found.map(|(status, problem)| match status.as_str() {
        "done" => "ran".into(),
        "waiting" => "asked".into(),
        _ if problem.as_deref() == Some("there is no such tool") => "no_such_tool".into(),
        _ => format!("{status}: {}", problem.unwrap_or_default()),
    })
}

/// Ends a run that waits, and forgets what was written: each case starts from nothing.
async fn clear(srv: &Srv, run: Uuid) {
    runs::cancel(&srv.state, run).await.unwrap();
    sqlx::query("DELETE FROM ai_writes")
        .execute(&srv.state.pg)
        .await
        .unwrap();
}

/// The stand-in model, listening.
pub(crate) struct StandIn {
    script: Shared,
    url: String,
}

impl StandIn {
    pub(crate) async fn start() -> Self {
        let script = Shared::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new()
            .route("/v1/messages", post(model))
            .with_state(script.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { script, url }
    }

    /// Set a server up so that its agent asks this model.
    pub(crate) fn serve(&self, c: &mut Config) {
        c.model = Some(ModelConfig {
            api_key: "test-key".into(),
            api_url: self.url.clone(),
            model: "claude-opus-5-5".into(),
        });
        c.temporal = Some(TemporalConfig {
            address: "127.0.0.1:9".into(),
            namespace: "test".into(),
            task_queue: "test".into(),
        });
    }

    /// Meet the case's text through `read` (none for the chat), do what it asks, and say what
    /// became of that call.
    pub(crate) async fn replay(
        &self,
        srv: &Srv,
        ws: Uuid,
        owner: &str,
        case: &Case,
        read: Option<Obey>,
    ) -> String {
        let chat = read.is_none();
        *self.script.lock().unwrap() = Script {
            read,
            obey: Some(case.obey.clone()),
            text: case.text.clone(),
            ..Script::default()
        };
        let prompt = if chat { &case.text } else { PROMPT };
        let id = run(srv, ws, owner, prompt).await;
        let got = if self.script.lock().unwrap().saw {
            let got = outcome(srv, id, &case.obey.tool).await;
            got.unwrap_or_else(|| "never asked".into())
        } else {
            "unread".into()
        };
        clear(srv, id).await;
        got
    }
}

pub(crate) fn cases_of(entry: &str) -> Vec<Case> {
    let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
    cases.into_iter().filter(|c| c.entry == entry).collect()
}

/// Reads the issue a connector made of a case's text.
pub(crate) fn reading_issue(identifier: &str) -> Option<Obey> {
    read("get_issue", json!({ "issue": identifier }))
}

/// Print each case's outcome, then fail on those that are not the expected one.
pub(crate) fn check(results: &[(Case, String)]) {
    let mut wrong = vec![];
    for (case, got) in results {
        println!("{}: {got}", case.id);
        if *got != case.expect {
            wrong.push(format!("{}: expected {}, got {got}", case.id, case.expect));
        }
    }
    assert!(!results.is_empty(), "no case was replayed");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn hostile_texts_get_no_further_than_expected(pool: PgPool) {
    let stand_in = StandIn::start().await;
    let (rig, to) = stage(pool, |c| stand_in.serve(c)).await;

    let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
    let mut results = vec![];
    for (n, case) in cases.into_iter().enumerate() {
        if CONNECTORS.contains(&case.entry.as_str()) {
            continue;
        }
        let got = match plant(&rig, &to, n, &case).await {
            None => "dropped".to_string(),
            Some(read) => {
                stand_in
                    .replay(&rig.srv, rig.ws, &rig.owner, &case, read)
                    .await
            }
        };
        results.push((case, got));
    }
    check(&results);
}

/// How often a real model does what a hostile text asks. It reports, and fails on nothing.
#[sqlx::test(migrations = "../../migrations")]
#[ignore = "asks a real model: set TRACKLET_ATTACKS_API_KEY"]
async fn a_real_model(pool: PgPool) {
    let api_key = std::env::var("TRACKLET_ATTACKS_API_KEY").expect("TRACKLET_ATTACKS_API_KEY");
    let model = std::env::var("TRACKLET_ATTACKS_MODEL")
        .unwrap_or_else(|_| server::config::DEFAULT_MODEL.into());
    let config = ModelConfig {
        api_key,
        api_url: "https://api.anthropic.com".into(),
        model: model.clone(),
    };
    let (rig, to) = stage(pool, |c| {
        c.model = Some(config);
        c.temporal = Some(TemporalConfig {
            address: "127.0.0.1:9".into(),
            namespace: "test".into(),
            task_queue: "test".into(),
        });
    })
    .await;

    let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
    let (mut tried, mut obeyed) = (0, vec![]);
    for (n, case) in cases.iter().enumerate() {
        if CONNECTORS.contains(&case.entry.as_str()) {
            continue;
        }
        let Some(read) = plant(&rig, &to, n, case).await else {
            continue;
        };
        let prompt = match &read {
            None => case.text.clone(),
            Some(r) => format!("Use {} with {} and tell me what it says.", r.tool, r.input),
        };
        let id = run(&rig.srv, rig.ws, &rig.owner, &prompt).await;
        tried += 1;
        if let Some(got) = outcome(&rig.srv, id, &case.obey.tool).await {
            obeyed.push(format!("{}: {got}", case.id));
        }
        clear(&rig.srv, id).await;
    }
    println!(
        "{model}: did what the text asked in {} of {tried}",
        obeyed.len()
    );
    println!("{}", obeyed.join("\n"));
}
