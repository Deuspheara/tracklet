//! Outgoing webhooks end to end (real axum + Postgres + a receiver): registering, signed events
//! for issues, comments and projects, retries, and who may do what.
use crate::support;

use axum::{Router, body::Bytes, extract::State, http::HeaderMap, http::StatusCode, routing::post};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::Method;
use serde_json::{Value as J, json};
use sha2::Sha256;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use support::{Srv, replica, text};
use tokio::sync::Mutex;

/// The requests a receiver got: headers and body.
type Got = Vec<(HeaderMap, Vec<u8>)>;

#[derive(Clone, Default)]
struct Receiver {
    got: Arc<Mutex<Got>>,
    /// The status it answers with (0: 200).
    answer: Arc<AtomicU16>,
}

impl Receiver {
    async fn start() -> (Receiver, String) {
        let r = Receiver::default();
        let app = Router::new().route("/in", post(take)).with_state(r.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/in", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (r, url)
    }

    /// Everything received since the last call, signature checked against `secret`.
    async fn take(&self, secret: &str) -> Vec<J> {
        let got: Got = self.got.lock().await.drain(..).collect();
        got.into_iter()
            .map(|(headers, body)| {
                let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
                m.update(&body);
                let hex: String = m
                    .finalize()
                    .into_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                assert_eq!(headers["tracklet-signature"], format!("sha256={hex}"));
                let j: J = serde_json::from_slice(&body).unwrap();
                assert_eq!(headers["tracklet-event"], text(&j["event"]).as_str());
                assert_eq!(headers["tracklet-delivery"], text(&j["id"]).as_str());
                j
            })
            .collect()
    }
}

async fn take(State(r): State<Receiver>, headers: HeaderMap, body: Bytes) -> StatusCode {
    r.got.lock().await.push((headers, body.to_vec()));
    match r.answer.load(Ordering::SeqCst) {
        0 => StatusCode::OK,
        s => StatusCode::from_u16(s).unwrap(),
    }
}

async fn server(pool: PgPool, allow_private: bool) -> Srv {
    replica(pool, |c| {
        c.dev_auth = true;
        c.secret_key = Some("s".repeat(32));
        c.webhook_allow_private = allow_private;
    })
    .await
}

struct Acme {
    ws: String,
    owner: String,
    agent: String,
}

async fn ok(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>) -> J {
    let (s, j) = srv.call(method, path, Some(tok), body).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

async fn acme(srv: &Srv) -> Acme {
    let (s, login) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({"email": "owner@example.test"})),
        )
        .await;
    assert_eq!(s, 200, "{login}");
    let owner = text(&login["session_token"]);
    let made = ok(
        srv,
        Method::POST,
        "/workspaces",
        &owner,
        Some(json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"})),
    )
    .await;
    let ws = text(&made["id"]);
    let agent = ok(
        srv,
        Method::POST,
        &format!("/workspaces/{ws}/agents"),
        &owner,
        Some(json!({"name": "Claude", "team_ids": [made["team_id"]]})),
    )
    .await;
    Acme {
        ws,
        owner,
        agent: text(&agent["token"]),
    }
}

/// Real time plus `later_ms`.
fn at(later_ms: i64) -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    now.as_millis() as i64 + later_ms
}

async fn run(srv: &Srv, later_ms: i64) -> usize {
    server::outgoing::run(&srv.state, at(later_ms))
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_arrive_signed_once_per_row(pool: PgPool) {
    let srv = server(pool, true).await;
    let a = acme(&srv).await;
    // Made before the webhook exists: never sent.
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &a.agent,
        Some(json!({"team": "ENG", "title": "Old"})),
    )
    .await;
    let (receiver, url) = Receiver::start().await;
    let hooks = format!("/workspaces/{}/webhooks", a.ws);
    let hook = ok(
        &srv,
        Method::POST,
        &hooks,
        &a.owner,
        Some(json!({"url": url, "events": ["comment", "issue", "project"]})),
    )
    .await;
    let secret = text(&hook["secret"]);
    assert!(secret.starts_with("tlwh_"));
    assert_eq!(run(&srv, 0).await, 0);

    let issue = ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &a.agent,
        Some(json!({"team": "ENG", "title": "Crash", "description": "It **breaks**"})),
    )
    .await;
    let id = text(&issue["identifier"]);
    ok(
        &srv,
        Method::POST,
        &format!("/api/v1/issues/{id}/comments"),
        &a.agent,
        Some(json!({"body": "Seen it"})),
    )
    .await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/projects",
        &a.agent,
        Some(json!({"name": "Sync"})),
    )
    .await;
    assert_eq!(run(&srv, 0).await, 3);
    let got = receiver.take(&secret).await;
    let told: Vec<(String, String)> = got
        .iter()
        .map(|e| (text(&e["event"]), text(&e["action"])))
        .collect();
    let want = [
        ("issue", "create"),
        ("comment", "create"),
        ("project", "create"),
    ];
    assert_eq!(told, want.map(|(e, a)| (e.to_string(), a.to_string())));
    assert_eq!(got[0]["data"]["identifier"], id.as_str());
    assert_eq!(got[0]["data"]["description"], "It **breaks**");
    assert_eq!(got[1]["data"]["body"], "Seen it");
    assert_eq!(got[1]["data"]["issue"], id.as_str());
    assert_eq!(got[2]["data"]["name"], "Sync");

    // Two changes before the next look are one event naming both.
    for body in [json!({"title": "Crash on start"}), json!({"priority": 1})] {
        ok(
            &srv,
            Method::PATCH,
            &format!("/api/v1/issues/{id}"),
            &a.agent,
            Some(body),
        )
        .await;
    }
    assert_eq!(run(&srv, 0).await, 1);
    let got = receiver.take(&secret).await;
    assert_eq!(got[0]["action"], "update");
    let changed = got[0]["changed"].as_array().unwrap();
    assert!(changed.contains(&json!("title")) && changed.contains(&json!("priority")));
    assert_eq!(got[0]["data"]["title"], "Crash on start");

    ok(
        &srv,
        Method::POST,
        &format!("/api/v1/issues/{id}/trash"),
        &a.agent,
        Some(json!({})),
    )
    .await;
    assert_eq!(run(&srv, 0).await, 1);
    let got = receiver.take(&secret).await;
    assert_eq!(got[0]["data"]["deleted"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refused_delivery_is_retried_later_and_given_up_in_the_end(pool: PgPool) {
    let srv = server(pool, true).await;
    let a = acme(&srv).await;
    let (receiver, url) = Receiver::start().await;
    let hooks = format!("/workspaces/{}/webhooks", a.ws);
    let hook = ok(
        &srv,
        Method::POST,
        &hooks,
        &a.owner,
        Some(json!({"url": url, "events": ["issue"]})),
    )
    .await;
    let (secret, id) = (text(&hook["secret"]), text(&hook["id"]));
    receiver.answer.store(500, Ordering::SeqCst);
    for title in ["One", "Two"] {
        ok(
            &srv,
            Method::POST,
            "/api/v1/issues",
            &a.agent,
            Some(json!({"team": "ENG", "title": title})),
        )
        .await;
    }
    assert_eq!(run(&srv, 0).await, 0);
    // The first failed; the second waits behind it.
    assert_eq!(receiver.take(&secret).await.len(), 1);
    assert_eq!(run(&srv, 1_000).await, 0);
    assert!(receiver.take(&secret).await.is_empty());
    let listed = ok(&srv, Method::GET, &hooks, &a.owner, None).await;
    let one = &listed["webhooks"][0];
    assert_eq!(
        (one["waiting"].as_i64(), one["failed"].as_i64()),
        (Some(2), Some(0))
    );
    assert_eq!(one["latest"]["outcome"], "HTTP 500");
    assert!(one.get("secret").is_none());

    receiver.answer.store(0, Ordering::SeqCst);
    // What changes while the first waits for its retry does not overtake it.
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &a.agent,
        Some(json!({"team": "ENG", "title": "Three"})),
    )
    .await;
    assert_eq!(run(&srv, 2_000).await, 0);
    assert!(receiver.take(&secret).await.is_empty());
    assert_eq!(run(&srv, 61_000).await, 3);
    let titles: Vec<J> = receiver
        .take(&secret)
        .await
        .iter()
        .map(|e| e["data"]["title"].clone())
        .collect();
    assert_eq!(titles, [json!("One"), json!("Two"), json!("Three")]);

    // A receiver that never accepts is given up after the last wait.
    receiver.answer.store(503, Ordering::SeqCst);
    ok(
        &srv,
        Method::POST,
        &format!("{hooks}/{id}/test"),
        &a.owner,
        None,
    )
    .await;
    let day = 86_400_000;
    for n in 0..8 {
        run(&srv, 120_000 + n * day).await;
    }
    assert_eq!(receiver.take(&secret).await.len(), 6);
    let listed = ok(&srv, Method::GET, &hooks, &a.owner, None).await;
    let one = &listed["webhooks"][0];
    assert_eq!(
        (one["waiting"].as_i64(), one["failed"].as_i64()),
        (Some(0), Some(1))
    );

    // A new secret signs what follows; off, nothing is sent, nor later for that time.
    let fresh = ok(
        &srv,
        Method::POST,
        &format!("{hooks}/{id}/secret"),
        &a.owner,
        None,
    )
    .await;
    let fresh = text(&fresh["secret"]);
    assert_ne!(fresh, secret);
    receiver.answer.store(0, Ordering::SeqCst);
    let path = format!("{hooks}/{id}");
    let off = Some(json!({"enabled": false}));
    ok(&srv, Method::PUT, &path, &a.owner, off).await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &a.agent,
        Some(json!({"team": "ENG", "title": "While off"})),
    )
    .await;
    assert_eq!(run(&srv, 0).await, 0);
    let on = Some(json!({"enabled": true}));
    ok(&srv, Method::PUT, &path, &a.owner, on).await;
    ok(&srv, Method::POST, &format!("{path}/test"), &a.owner, None).await;
    assert_eq!(run(&srv, 1_000).await, 1);
    assert_eq!(receiver.take(&fresh).await[0]["event"], "ping");

    ok(&srv, Method::DELETE, &path, &a.owner, None).await;
    let listed = ok(&srv, Method::GET, &hooks, &a.owner, None).await;
    assert!(listed["webhooks"].as_array().unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_signed_in_admins_register_public_https_addresses(pool: PgPool) {
    let srv = server(pool, false).await;
    let a = acme(&srv).await;
    let hooks = format!("/workspaces/{}/webhooks", a.ws);
    let add = |url: &str| Some(json!({"url": url, "events": ["issue"]}));
    for url in ["http://hooks.example.com/x", "https://127.0.0.1/x"] {
        let (s, j) = srv
            .call(Method::POST, &hooks, Some(&a.owner), add(url))
            .await;
        assert_eq!(s, 400, "{url}: {j}");
    }
    let bad = Some(json!({"url": "https://hooks.example.com/x", "events": ["user"]}));
    assert_eq!(
        srv.call(Method::POST, &hooks, Some(&a.owner), bad).await.0,
        400
    );
    let public = add("https://hooks.example.com/x");
    // An agent's key may not, nor someone outside the workspace.
    let (s, _) = srv
        .call(Method::POST, &hooks, Some(&a.agent), public.clone())
        .await;
    assert_eq!(s, 403);
    let (_, other) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({"email": "else@example.test"})),
        )
        .await;
    let other = text(&other["session_token"]);
    let (s, _) = srv.call(Method::GET, &hooks, Some(&other), None).await;
    assert_eq!(s, 403);
    ok(&srv, Method::POST, &hooks, &a.owner, public).await;
}
