//! A trial of agent runs by hand, in the browser: a real server, worker and Temporal, a stand-in
//! GitHub and a stand-in model. Nothing leaves this machine and no key is spent.
//!
//! `TRIAL_FILE=/tmp/trial TEMPORAL_ADDRESS=127.0.0.1:7233 cargo test -p worker --test
//! agent_trial -- --ignored`, then point the web app at the address written in the file
//! (`TRACKLET_API=… bun run dev`) and sign in as `ada@example.test`. It stops when `TRIAL_FILE`
//! is removed, or after an hour.
//!
//! The stand-in streams its reasoning and its answer as the real API does, and picks what to do
//! from a word in the last message: "next" searches the issues, "create" files one, "delete" asks
//! to remove ENG-1, "link" links a pull request; "expensive" reports a huge use of tokens and
//! "slow" waits a minute.
#![allow(unused_macros)]
#[macro_use]
mod common;

use axum::body::Body;
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use common::*;
use connectors::fake::Pull;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static TURNS: AtomicU64 = AtomicU64::new(0);

/// The first word starting with `prefix` that carries a number.
fn named(text: &str, prefix: &str) -> Option<String> {
    let at = text.find(prefix)?;
    let digits: String = text[at + prefix.len()..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then(|| format!("{prefix}{digits}"))
}

/// What to reason, then what to do or say, for the last thing asked.
fn script(messages: &[J]) -> (&'static str, J, String) {
    let prompt = last_asked(messages);
    let (thought, block) = chosen(messages, &prompt);
    (thought, block, prompt.1)
}

/// Where the last message the person wrote is, and what it says.
fn last_asked(messages: &[J]) -> (usize, String) {
    let asked = messages.iter().rposition(|m| {
        m["role"] == "user"
            && m["content"]
                .as_array()
                .is_some_and(|c| c.iter().any(|b| b["type"] == "text"))
    });
    let asked = asked.unwrap_or(0);
    let prompt = messages[asked]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| b["text"].as_str())
        .collect::<String>()
        .to_lowercase();
    (asked, prompt)
}

fn chosen(messages: &[J], (asked, prompt): &(usize, String)) -> (&'static str, J) {
    let turn = TURNS.fetch_add(1, Ordering::SeqCst);
    let asked = *asked;
    let results: Vec<&J> = messages[asked + 1..]
        .iter()
        .filter_map(|m| m["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .collect();
    let refused = results.last().is_some_and(|r| r["is_error"] == true);
    let tool = |name: &str, input: J| json!({ "type": "tool_use", "id": format!("toolu_{turn}"), "name": name, "input": input });
    let text = |said: &str| json!({ "type": "text", "text": said });
    let issue = named(&prompt.to_uppercase(), "ENG-").unwrap_or_else(|| "ENG-1".into());
    if prompt.contains("link") {
        let pull = named(prompt, "#").unwrap_or_else(|| "#1".into());
        return match results.len() {
            0 => (
                "I should read the issue before linking anything to it.",
                tool("get_issue", json!({ "issue": issue })),
            ),
            1 => (
                "Now the link, with a short comment for the author.",
                tool(
                    "link_pr_to_issue",
                    json!({
                        "issue": issue,
                        "pull_request": format!("{REPO}{pull}"),
                        "comment": format!("Tracked in {issue}."),
                    }),
                ),
            ),
            _ if refused => ("It was not allowed.", text("I changed nothing.")),
            _ => (
                "Done. I will say what happened.",
                text(&format!(
                    "I linked `{REPO}{pull}` to {issue} and left a comment."
                )),
            ),
        };
    }
    if prompt.contains("create") {
        return match results.len() {
            0 => (
                "The person wants a new issue in the Eng team.",
                tool(
                    "create_issue",
                    json!({ "team": "ENG", "title": "Add a skill tree", "priority": 2 }),
                ),
            ),
            _ => (
                "Filed.",
                text("I filed it. Say if the title or priority should change."),
            ),
        };
    }
    if prompt.contains("delete") {
        return match results.len() {
            0 => (
                "Deleting removes things, so the person will be asked.",
                tool("delete_issue", json!({ "issue": issue })),
            ),
            _ if refused => ("They declined.", text("I left the issue as it was.")),
            _ => (
                "Removed.",
                text("It is deleted. It can be restored for 30 days."),
            ),
        };
    }
    if prompt.contains("next") {
        return match results.len() {
            0 => (
                "The person asks what comes next. I will look at the open issues of the team \
                 rather than guess.",
                tool("search_issues", json!({ "team": "ENG", "open": true })),
            ),
            _ => (
                "Four are open. I will order them by what unblocks the others.",
                text(
                    "## What to do next\n\n1. **ENG-1** first: it blocks the rest.\n2. Then \
                     ENG-2.\n\n| Issue | Why |\n|---|---|\n| ENG-1 | Unblocks sync |\n| ENG-2 \
                     | Small and visible |\n\nAsk me to `create` an issue for anything missing.",
                ),
            ),
        };
    }
    (
        "A greeting or something I have no tool for.",
        text("I can search, file and change issues. Try **what is next?**"),
    )
}

/// The reply as the API streams it, a few characters at a time.
async fn answer(Json(body): Json<J>) -> Response {
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let (thought, block, prompt) = script(&messages);
    let slow = prompt.contains("slow");
    let input = if prompt.contains("expensive") {
        900_000
    } else {
        4_200
    };
    let mut events = vec![json!({
        "type": "message_start",
        "message": { "model": "claude-opus-5-5", "usage": { "input_tokens": input, "output_tokens": 1 } },
    })];
    let pieces = |text: &str| -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        chars.chunks(6).map(|c| c.iter().collect()).collect()
    };
    let start = |index: usize, block: J| json!({ "type": "content_block_start", "index": index, "content_block": block });
    let delta = |index: usize, delta: J| json!({ "type": "content_block_delta", "index": index, "delta": delta });
    let stop = |index: usize| json!({ "type": "content_block_stop", "index": index });
    events.push(start(
        0,
        json!({ "type": "thinking", "thinking": "", "signature": "" }),
    ));
    for piece in pieces(thought) {
        events.push(delta(
            0,
            json!({ "type": "thinking_delta", "thinking": piece }),
        ));
    }
    events.push(delta(
        0,
        json!({ "type": "signature_delta", "signature": "sig" }),
    ));
    events.push(stop(0));
    let calls = block["type"] == "tool_use";
    if calls {
        let mut empty = block.clone();
        empty["input"] = json!({});
        events.push(start(1, empty));
        events.push(delta(
            1,
            json!({ "type": "input_json_delta", "partial_json": block["input"].to_string() }),
        ));
    } else {
        events.push(start(1, json!({ "type": "text", "text": "" })));
        for piece in pieces(block["text"].as_str().unwrap_or_default()) {
            events.push(delta(1, json!({ "type": "text_delta", "text": piece })));
        }
    }
    events.push(stop(1));
    events.push(json!({
        "type": "message_delta",
        "delta": { "stop_reason": if calls { "tool_use" } else { "end_turn" } },
        "usage": { "output_tokens": 180 },
    }));
    events.push(json!({ "type": "message_stop" }));
    let stream = futures::stream::unfold(events.into_iter(), move |mut left| async move {
        let event = left.next()?;
        let wait = if slow && event["type"] == "content_block_start" {
            30_000
        } else {
            60
        };
        tokio::time::sleep(Duration::from_millis(wait)).await;
        let line = format!("data: {event}\n\n");
        Some((Ok::<_, std::io::Error>(line), left))
    });
    Response::builder()
        .header("content-type", "text/event-stream")
        .body(Body::from_stream(stream))
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "runs until stopped: a trial by hand"]
async fn a_trial_in_the_browser(pool: PgPool) {
    let Ok(file) = std::env::var("TRIAL_FILE") else {
        panic!("set TRIAL_FILE to where the server's address is written");
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route("/v1/messages", post(answer));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let rig = rig_with(pool, 43_200, 4, Some(model)).await;
    rig.connect().await;
    let titles = [
        "Retry a failed sync",
        "Keep the draft on close",
        "Faster board paint",
        "Tidy the settings page",
    ];
    for (n, title) in titles.iter().enumerate() {
        let path = format!("/api/v1/issues/ENG-{}", n + 1);
        rig.call(
            reqwest::Method::PATCH,
            &path,
            json!({ "workspace": rig.ws, "title": title, "priority": n + 1 }),
        )
        .await;
    }
    let pulls = [
        ("Retry a failed sync", "retry-sync"),
        ("Keep the draft on close", "keep-draft"),
        ("Faster board paint", "board-paint"),
        ("Tidy the settings page", "tidy-settings"),
    ];
    for (n, (title, branch)) in pulls.iter().enumerate() {
        rig.fake
            .put_pull(REPO, Pull::open(n as i64 + 1, title, branch));
    }
    std::fs::write(&file, &rig.base).unwrap();
    for _ in 0..3_600 {
        if !std::path::Path::new(&file).exists() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let _ = std::fs::remove_file(&file);
}
