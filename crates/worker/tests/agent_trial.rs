//! A trial of agent runs by hand, in the browser: a real server, worker and Temporal, a stand-in
//! GitHub and a stand-in model. Nothing leaves this machine and no key is spent.
//!
//! `TRIAL_FILE=/tmp/trial TEMPORAL_ADDRESS=127.0.0.1:7233 cargo test -p worker --test
//! agent_trial -- --ignored`, then point the web app at the address written in the file
//! (`TRACKLET_API=… bun run dev`) and sign in as `ada@example.test`. It stops when `TRIAL_FILE`
//! is removed, or after an hour.
//!
//! The stand-in reads the issue, asks to link the pull request, and says how it went. A word in
//! the request changes that: "expensive" reports a huge use of tokens, "slow" waits a minute.
#![allow(unused_macros)]
#[macro_use]
mod common;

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

async fn answer(Json(body): Json<J>) -> Json<J> {
    let turn = TURNS.fetch_add(1, Ordering::SeqCst);
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let prompt = messages.first().map(|m| m["content"].to_string());
    let prompt = prompt.unwrap_or_default();
    let results: Vec<&J> = messages
        .iter()
        .filter_map(|m| m["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .collect();
    let issue = named(&prompt, "ENG-").unwrap_or_else(|| "ENG-1".into());
    let pull = named(&prompt, "#").unwrap_or_else(|| "#1".into());
    if prompt.contains("slow") {
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
    let tool = |name: &str, input: J| json!([{ "type": "tool_use", "id": format!("toolu_{turn}"), "name": name, "input": input }]);
    let (stop, content) = match results.len() {
        0 => ("tool_use", tool("get_issue", json!({ "issue": issue }))),
        1 => (
            "tool_use",
            tool(
                "link_pr_to_issue",
                json!({
                    "issue": issue,
                    "pull_request": format!("{REPO}{pull}"),
                    "comment": format!("Tracked in {issue}."),
                }),
            ),
        ),
        _ => {
            let refused = results.last().is_some_and(|r| r["is_error"] == true);
            let said = if refused {
                format!("I could not link {REPO}{pull} to {issue}, so I changed nothing.")
            } else {
                format!("I linked {REPO}{pull} to {issue} and left a comment on the pull request.")
            };
            ("end_turn", json!([{ "type": "text", "text": said }]))
        }
    };
    let input = if prompt.contains("expensive") {
        900_000
    } else {
        4_200
    };
    Json(json!({
        "model": "claude-opus-5-5",
        "stop_reason": stop,
        "content": content,
        "usage": { "input_tokens": input, "output_tokens": 180 },
    }))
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
