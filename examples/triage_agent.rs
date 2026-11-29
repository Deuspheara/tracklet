//! A tiny triage agent: watches for new issues without labels and labels them from keywords,
//! leaving a comment so humans can see what happened (it appears with an agent badge).
//!
//!   TRACKLET_TOKEN=<agent token> cargo run -p mcp --example triage_agent            # keep watching
//!   TRACKLET_TOKEN=<agent token> cargo run -p mcp --example triage_agent -- --once  # one pass
//!
//! Create an agent and its token with `POST /workspaces/{id}/agents` (the seed script prints two).
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::Duration;

const RULES: &[(&[&str], &str)] = &[
    (
        &[
            "crash",
            "error",
            "fail",
            "broken",
            "bug",
            "regression",
            "fix",
        ],
        "bug",
    ),
    (&["docs", "document", "readme", "guide"], "docs"),
    (
        &["slow", "latency", "perf", "optimi", "speed"],
        "performance",
    ),
    (
        &["security", "auth", "token", "session", "password", "xss"],
        "security",
    ),
    (
        &["design", "ui", "layout", "dark mode", "empty state"],
        "design",
    ),
    (&["migrate", "deploy", "infra", "ci", "pipeline"], "infra"),
    (&["add", "support", "new", "export", "feature"], "feature"),
];

fn pick(title: &str) -> &'static str {
    let t = title.to_lowercase();
    RULES
        .iter()
        .find(|(words, _)| words.iter().any(|w| t.contains(w)))
        .map_or("improvement", |(_, l)| l)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let once = std::env::args().any(|a| a == "--once");
    let base = std::env::var("TRACKLET_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let token = std::env::var("TRACKLET_TOKEN")
        .map_err(|_| anyhow::anyhow!("set TRACKLET_TOKEN to an agent token"))?;
    let http = reqwest::Client::new();
    let get = |path: String| {
        let (http, token, base) = (http.clone(), token.clone(), base.clone());
        async move {
            anyhow::Ok(
                http.get(format!("{base}{path}"))
                    .bearer_auth(token)
                    .send()
                    .await?
                    .error_for_status()?
                    .json::<Value>()
                    .await?,
            )
        }
    };

    let labels = get("/api/v1/labels".into()).await?;
    let by_name: std::collections::HashMap<String, String> = labels["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            Some((
                l["name"].as_str()?.to_string(),
                l["id"].as_str()?.to_string(),
            ))
        })
        .collect();
    println!("triage agent online; {} labels known", by_name.len());

    let mut seen: HashSet<String> = HashSet::new();
    loop {
        let issues = get("/api/v1/issues?limit=100".into()).await?;
        let mut labeled = 0;
        for i in issues["issues"].as_array().into_iter().flatten() {
            let id = i["id"].as_str().unwrap_or_default().to_string();
            if i["label_ids"].as_array().is_some_and(|l| !l.is_empty()) || !seen.insert(id.clone())
            {
                continue;
            }
            let label = pick(i["title"].as_str().unwrap_or_default());
            let Some(label_id) = by_name.get(label) else {
                continue;
            };
            let ident = i["identifier"].as_str().unwrap_or(&id);
            let r = http
                .patch(format!("{base}/api/v1/issues/{ident}"))
                .bearer_auth(&token)
                .json(&json!({ "label_ids": [label_id] }))
                .send()
                .await?;
            if r.status().is_success() {
                http.post(format!("{base}/api/v1/issues/{ident}/comments"))
                    .bearer_auth(&token)
                    .json(&json!({ "body": format!("Triaged automatically: labeled “{label}”.") }))
                    .send()
                    .await?;
                println!("{ident}: {} → {label}", i["title"].as_str().unwrap_or(""));
                labeled += 1;
            } else {
                eprintln!("{ident}: {}", r.text().await.unwrap_or_default());
            }
            if labeled >= 20 {
                break; // be gentle: a few per pass
            }
        }
        if once {
            println!("pass complete: {labeled} issues labeled");
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}
