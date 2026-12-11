//! Tracklet as an OAuth provider end to end (real axum + Postgres, ADR 0027): an app registers,
//! is sent to consent, gets a code and tokens, refreshes; a reused refresh token or code ends its
//! family; an assistant's writes go through the agent gate; an automation subscribes to webhooks
//! and does not hear its own changes; a member's subscription hears only what they can read;
//! revoking ends tokens and subscriptions.
use crate::support;

use axum::{Router, body::Bytes, extract::State, http::StatusCode, routing::post};
use base64::Engine as _;
use reqwest::{Method, header};
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::Arc;
use support::{Srv, replica, text};
use tokio::sync::Mutex;

const VERIFIER: &str = "a-verifier-of-enough-length-0123456789-abcdefghijk";

fn challenge() -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER.as_bytes()))
}

async fn serve(pool: PgPool) -> Srv {
    replica(pool, |c| {
        c.dev_auth = true;
        c.secret_key = Some("s".repeat(32));
        c.webhook_allow_private = true;
    })
    .await
}

/// A signed-in browser: its cookie, and the same session as a bearer token.
struct Browser {
    cookie: String,
    token: String,
}

async fn browser(srv: &Srv, email: &str) -> Browser {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let cookie = r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let token = cookie.split_once('=').unwrap().1.to_string();
    Browser { cookie, token }
}

impl Browser {
    async fn web(&self, srv: &Srv, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let mut r = srv
            .http
            .request(method, format!("{}/api/web{path}", srv.base))
            .header(header::COOKIE, &self.cookie)
            .header("x-tracklet-web", "1");
        if let Some(b) = body {
            r = r.json(&b);
        }
        let r = r.send().await.unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(J::Null))
    }
}

async fn ok(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>) -> J {
    let (s, j) = srv.call(method, path, Some(tok), body).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

/// The owner of workspace `acme` (team ENG): their browser and the workspace id.
async fn acme(srv: &Srv) -> (Browser, String, String) {
    let owner = browser(srv, "owner@example.test").await;
    let made = ok(
        srv,
        Method::POST,
        "/workspaces",
        &owner.token,
        Some(json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"})),
    )
    .await;
    (owner, text(&made["id"]), text(&made["team_id"]))
}

fn no_redirects() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

/// Start an authorization as `client`: the consent request's id.
async fn start(srv: &Srv, client: &str, redirect: &str, scope: &str) -> String {
    let r = no_redirects()
        .get(format!("{}/oauth/authorize", srv.base))
        .query(&[
            ("response_type", "code"),
            ("client_id", client),
            ("redirect_uri", redirect),
            ("code_challenge", &challenge()),
            ("code_challenge_method", "S256"),
            ("scope", scope),
            ("state", "st4te"),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 303, "{}", r.text().await.unwrap());
    let to = r.headers()[header::LOCATION].to_str().unwrap().to_string();
    let (path, id) = to.split_once("?request=").unwrap();
    assert!(path.ends_with("/app/oauth/consent"), "{to}");
    id.to_string()
}

/// Agree in `owner`'s browser: the code sent back.
async fn consent(srv: &Srv, owner: &Browser, request: &str, ws: &str) -> String {
    let (s, done) = owner
        .web(
            srv,
            Method::POST,
            &format!("/oauth/requests/{request}/approve"),
            Some(json!({ "workspace_id": ws })),
        )
        .await;
    assert_eq!(s, 200, "{done}");
    let to = url::Url::parse(&text(&done["redirect_to"])).unwrap();
    let q: std::collections::HashMap<_, _> = to.query_pairs().into_owned().collect();
    assert_eq!(q["state"], "st4te");
    assert_eq!(q["iss"], srv.base);
    q["code"].clone()
}

async fn token_call(srv: &Srv, form: &[(&str, &str)], basic: Option<(&str, &str)>) -> (u16, J) {
    let mut r = srv
        .http
        .post(format!("{}/oauth/token", srv.base))
        .form(form);
    if let Some((id, secret)) = basic {
        r = r.basic_auth(id, Some(secret));
    }
    let r = r.send().await.unwrap();
    (r.status().as_u16(), r.json().await.unwrap())
}

async fn exchange(srv: &Srv, client: &str, code: &str, redirect: &str, secret: Option<&str>) -> J {
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect),
        ("code_verifier", VERIFIER),
    ];
    if secret.is_none() {
        form.push(("client_id", client));
    }
    let (s, j) = token_call(srv, &form, secret.map(|s| (client, s))).await;
    assert_eq!(s, 200, "{j}");
    j
}

async fn refresh(srv: &Srv, client: &str, refresh: &str) -> (u16, J) {
    token_call(
        srv,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", client),
        ],
        None,
    )
    .await
}

async fn status(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>) -> u16 {
    srv.call(method, path, Some(tok), body).await.0
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_assistant_connects_refreshes_and_a_reused_token_ends_its_family(pool: PgPool) {
    let srv = serve(pool).await;
    let (owner, ws, _) = acme(&srv).await;
    let meta = ok(
        &srv,
        Method::GET,
        "/.well-known/oauth-authorization-server",
        "x",
        None,
    )
    .await;
    assert_eq!(meta["code_challenge_methods_supported"], json!(["S256"]));
    assert_eq!(meta["client_id_metadata_document_supported"], true);

    let (s, reg) = srv
        .call(
            Method::POST,
            "/oauth/register",
            None,
            Some(
                json!({"client_name": "Test assistant", "redirect_uris": ["http://127.0.0.1/cb"]}),
            ),
        )
        .await;
    assert_eq!(s, 201, "{reg}");
    let client = text(&reg["client_id"]);
    // A loopback address may come back on any port.
    let redirect = "http://127.0.0.1:5555/cb";
    let request = start(&srv, &client, redirect, "read write webhooks").await;
    let (s, shown) = owner
        .web(
            &srv,
            Method::GET,
            &format!("/oauth/requests/{request}"),
            None,
        )
        .await;
    assert_eq!(s, 200, "{shown}");
    assert_eq!(shown["client_name"], "Test assistant");
    assert_eq!(shown["verified"], false);
    assert_eq!(shown["kind"], "assistant");
    assert!(shown["domain"].is_null());
    // An assistant never subscribes.
    assert_eq!(shown["scopes"], json!(["read", "write", "comment"]));
    assert_eq!(shown["workspaces"][0]["id"], ws.as_str());

    let code = consent(&srv, &owner, &request, &ws).await;
    // The request is answered once.
    let (s, _) = owner
        .web(
            &srv,
            Method::POST,
            &format!("/oauth/requests/{request}/deny"),
            None,
        )
        .await;
    assert_eq!(s, 404);
    let first = exchange(&srv, &client, &code, redirect, None).await;
    let access = text(&first["access_token"]);
    assert_eq!(first["token_type"], "Bearer");

    // It reads the public API, never writes around the gate, and reaches nothing else.
    ok(&srv, Method::GET, "/api/v1/teams", &access, None).await;
    let issue = Some(json!({"team": "ENG", "title": "Direct"}));
    assert_eq!(
        status(&srv, Method::POST, "/api/v1/issues", &access, issue).await,
        403
    );
    let agent = Some(json!({"name": "Sneaky"}));
    let path = format!("/workspaces/{ws}/agents");
    assert_eq!(status(&srv, Method::POST, &path, &access, agent).await, 403);
    let path = format!("/workspaces/{ws}/tokens");
    let key = Some(json!({"name": "k"}));
    assert_eq!(status(&srv, Method::POST, &path, &access, key).await, 403);
    assert_eq!(status(&srv, Method::GET, "/me", &access, None).await, 403);
    let hook = Some(json!({"url": "https://hooks.example.test/x", "events": ["issue"]}));
    assert_eq!(
        status(&srv, Method::POST, "/api/v1/webhooks", &access, hook).await,
        403
    );

    // A code is used once; used again, what it gave ends.
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect),
        ("code_verifier", VERIFIER),
        ("client_id", client.as_str()),
    ];
    let (s, j) = token_call(&srv, &form, None).await;
    assert_eq!((s, j["error"].as_str()), (400, Some("invalid_grant")));
    assert_eq!(
        status(&srv, Method::GET, "/api/v1/teams", &access, None).await,
        401
    );
    form.clear();

    // Connect again and refresh: one access token lives per family.
    let request = start(&srv, &client, redirect, "read write").await;
    let code = consent(&srv, &owner, &request, &ws).await;
    let one = exchange(&srv, &client, &code, redirect, None).await;
    let r1 = text(&one["refresh_token"]);
    let (s, two) = refresh(&srv, &client, &r1).await;
    assert_eq!(s, 200, "{two}");
    let old = text(&one["access_token"]);
    assert_eq!(
        status(&srv, Method::GET, "/api/v1/teams", &old, None).await,
        401
    );
    let r2 = text(&two["refresh_token"]);
    // Another client holding it is refused.
    let (s, _) = refresh(&srv, "tldc_someone_else", &r2).await;
    assert_eq!(s, 401);
    // Two requests racing: the second gets a pair and the first's ends.
    let (s, three) = refresh(&srv, &client, &r1).await;
    assert_eq!(s, 200, "{three}");
    assert_eq!(refresh(&srv, &client, &r2).await.0, 400);
    let a3 = text(&three["access_token"]);
    ok(&srv, Method::GET, "/api/v1/teams", &a3, None).await;
    // Presented again after the grace: a theft, and the whole family ends.
    sqlx::query(
        "UPDATE oauth_refresh SET used_at = now() - interval '1 hour' WHERE used_at IS NOT NULL",
    )
    .execute(&srv.state.pg)
    .await
    .unwrap();
    let (s, j) = refresh(&srv, &client, &r1).await;
    assert_eq!((s, j["error"].as_str()), (400, Some("invalid_grant")));
    assert_eq!(
        status(&srv, Method::GET, "/api/v1/teams", &a3, None).await,
        401
    );
    let r3 = text(&three["refresh_token"]);
    assert_eq!(refresh(&srv, &client, &r3).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn authorize_shows_problems_and_never_redirects_them(pool: PgPool) {
    let srv = serve(pool).await;
    let get = |q: Vec<(&'static str, String)>| {
        let base = srv.base.clone();
        async move {
            no_redirects()
                .get(format!("{base}/oauth/authorize"))
                .query(&q)
                .send()
                .await
                .unwrap()
        }
    };
    let (_, reg) = srv
        .call(
            Method::POST,
            "/oauth/register",
            None,
            Some(json!({"redirect_uris": ["https://app.example.test/cb"]})),
        )
        .await;
    let client = text(&reg["client_id"]);
    let good = |redirect: &str, method: &str| {
        vec![
            ("response_type", "code".to_string()),
            ("client_id", client.clone()),
            ("redirect_uri", redirect.to_string()),
            ("code_challenge", challenge()),
            ("code_challenge_method", method.to_string()),
        ]
    };
    for q in [
        good("https://evil.example.test/cb", "S256"),
        good("https://app.example.test/cb", "plain"),
    ] {
        let r = get(q).await;
        assert_eq!(r.status(), 400);
        assert!(r.headers().get(header::LOCATION).is_none());
        let csp = r.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(csp.contains("frame-ancestors 'none'"));
    }
    let (s, j) = srv
        .call(
            Method::POST,
            "/oauth/register",
            None,
            Some(json!({"redirect_uris": ["javascript:alert(1)"]})),
        )
        .await;
    assert_eq!(
        (s, j["error"].as_str()),
        (400, Some("invalid_client_metadata"))
    );
}

/// Receives deliveries.
#[derive(Clone, Default)]
struct Receiver(Arc<Mutex<Vec<J>>>);

async fn take(State(r): State<Receiver>, body: Bytes) -> StatusCode {
    r.0.lock()
        .await
        .push(serde_json::from_slice(&body).unwrap());
    StatusCode::OK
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

    async fn titles(&self) -> Vec<String> {
        self.0
            .lock()
            .await
            .drain(..)
            .map(|j| text(&j["data"]["title"]))
            .collect()
    }
}

async fn deliver(srv: &Srv) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    server::outgoing::run(&srv.state, now).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_automation_hears_others_not_itself_until_revoked(pool: PgPool) {
    let srv = serve(pool).await;
    let (owner, ws, _) = acme(&srv).await;
    let redirect = "https://automation.example.test/oauth/cb";
    let (client, secret) =
        server::oauth::clients::register_ours(&srv.state, "Automations", &[redirect.into()])
            .await
            .unwrap();
    let request = start(&srv, &client, redirect, "write webhooks").await;
    let (_, shown) = owner
        .web(
            &srv,
            Method::GET,
            &format!("/oauth/requests/{request}"),
            None,
        )
        .await;
    assert_eq!(shown["domain"], "automation.example.test");
    assert_eq!(shown["verified"], true);
    assert_eq!(shown["kind"], "automation");
    let code = consent(&srv, &owner, &request, &ws).await;
    // Our clients prove who they are.
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect),
        ("code_verifier", VERIFIER),
    ];
    let (s, _) = token_call(&srv, &form, Some((&client, "wrong"))).await;
    assert_eq!(s, 401);
    let app = exchange(&srv, &client, &code, redirect, Some(&secret)).await;
    let app = text(&app["access_token"]);

    let (receiver, url) = Receiver::start().await;
    let hook = ok(
        &srv,
        Method::POST,
        "/api/v1/webhooks",
        &app,
        Some(json!({"target_url": url, "events": ["issue"]})),
    )
    .await;
    assert!(text(&hook["secret"]).starts_with("tlwh_"));
    let listed = ok(&srv, Method::GET, "/api/v1/webhooks", &app, None).await;
    assert_eq!(listed["webhooks"].as_array().unwrap().len(), 1);
    // The admin page lists the admin's webhooks only.
    let page = ok(
        &srv,
        Method::GET,
        &format!("/workspaces/{ws}/webhooks"),
        &owner.token,
        None,
    )
    .await;
    assert!(page["webhooks"].as_array().unwrap().is_empty());

    let new = |title: &str| Some(json!({"team": "ENG", "title": title, "workspace": ws}));
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &owner.token,
        new("From a person"),
    )
    .await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &app,
        new("From the app"),
    )
    .await;
    deliver(&srv).await;
    assert_eq!(receiver.titles().await, ["From a person"]);

    // The polling list has the same shape as a delivery.
    let polled = ok(&srv, Method::GET, "/api/v1/triggers/issue", &app, None).await;
    let item = &polled["items"][0];
    assert_eq!(item["data"]["title"], "From the app");
    for key in [
        "id",
        "version",
        "event",
        "action",
        "workspace_id",
        "created_at",
        "data",
        "origin",
    ] {
        assert!(item.get(key).is_some(), "{key}: {item}");
    }

    // What it did, listed for its person; revoked, its tokens and subscriptions end.
    let (_, apps) = owner.web(&srv, Method::GET, "/connected-apps", None).await;
    let grant = text(&apps[0]["id"]);
    assert_eq!(apps[0]["name"], "Automations");
    assert_eq!(apps[0]["changes"], 1);
    assert_eq!(apps[0]["webhooks"], 1);
    let (s, did) = owner
        .web(
            &srv,
            Method::GET,
            &format!("/connected-apps/{grant}/changes"),
            None,
        )
        .await;
    assert_eq!(s, 200, "{did}");
    assert_eq!(
        (did[0]["model"].as_str(), did[0]["action"].as_str()),
        (Some("issue"), Some("create"))
    );
    let (s, _) = owner
        .web(
            &srv,
            Method::DELETE,
            &format!("/connected-apps/{grant}"),
            None,
        )
        .await;
    assert_eq!(s, 200);
    assert_eq!(
        status(&srv, Method::GET, "/api/v1/teams", &app, None).await,
        401
    );
    let hooks: i64 = sqlx::query_scalar("SELECT count(*) FROM webhooks")
        .fetch_one(&srv.state.pg)
        .await
        .unwrap();
    assert_eq!(hooks, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_members_subscription_hears_only_what_they_read(pool: PgPool) {
    let srv = serve(pool).await;
    let (owner, ws, eng) = acme(&srv).await;
    // A guest of team ENG only.
    let invited = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{ws}/invitations"),
        &owner.token,
        Some(json!({"email": "guest@example.test", "role": 0, "team_id": eng})),
    )
    .await;
    let guest = browser(&srv, "guest@example.test").await;
    ok(
        &srv,
        Method::POST,
        "/invitations/accept",
        &guest.token,
        Some(json!({"token": invited["token"]})),
    )
    .await;
    let (s, ops) = owner
        .web(
            &srv,
            Method::POST,
            &format!("/workspaces/{ws}/teams"),
            Some(json!({"name": "Ops", "key": "OPS"})),
        )
        .await;
    assert_eq!(s, 200, "{ops}");
    let key = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{ws}/tokens"),
        &guest.token,
        Some(json!({"name": "hooks", "scopes": "read webhooks"})),
    )
    .await;
    let key = text(&key["token"]);
    // Only an admin may name a private address: the receiver's is put in place after.
    let public = "https://hooks.example.test/in";
    let hook = Some(json!({"url": "http://127.0.0.1:9/in", "events": ["issue"]}));
    assert_eq!(
        status(&srv, Method::POST, "/api/v1/webhooks", &key, hook).await,
        400
    );
    let hook = Some(json!({"url": public, "events": ["issue"]}));
    ok(&srv, Method::POST, "/api/v1/webhooks", &key, hook).await;
    let (receiver, url) = Receiver::start().await;
    sqlx::query("UPDATE webhooks SET url = $1")
        .bind(&url)
        .execute(&srv.state.pg)
        .await
        .unwrap();
    for (team, title) in [("ENG", "Seen by the guest"), ("OPS", "Not for the guest")] {
        let body = Some(json!({"team": team, "title": title, "workspace": ws}));
        ok(&srv, Method::POST, "/api/v1/issues", &owner.token, body).await;
    }
    deliver(&srv).await;
    assert_eq!(receiver.titles().await, ["Seen by the guest"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn mcp_says_where_to_sign_in_and_gates_an_assistant(pool: PgPool) {
    let srv = serve(pool).await;
    let (owner, ws, _) = acme(&srv).await;
    let rpc = |token: Option<String>, body: J| {
        let base = srv.base.clone();
        async move {
            let mut r = reqwest::Client::new()
                .post(format!("{base}/mcp"))
                .header("accept", "application/json, text/event-stream")
                .header("mcp-protocol-version", "2025-06-18")
                .json(&body);
            if let Some(t) = token {
                r = r.bearer_auth(t);
            }
            r.send().await.unwrap()
        }
    };
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}});
    let r = rpc(None, list.clone()).await;
    assert_eq!(r.status(), 401);
    let challenge = r.headers()[header::WWW_AUTHENTICATE]
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        challenge.contains(&format!(
            "resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\"",
            srv.base
        )),
        "{challenge}"
    );
    let prm = ok(
        &srv,
        Method::GET,
        "/.well-known/oauth-protected-resource/mcp",
        "x",
        None,
    )
    .await;
    assert_eq!(prm["resource"], format!("{}/mcp", srv.base));

    let (_, reg) = srv
        .call(
            Method::POST,
            "/oauth/register",
            None,
            Some(json!({"client_name": "Assistant", "redirect_uris": ["http://127.0.0.1/cb"]})),
        )
        .await;
    let client = text(&reg["client_id"]);
    let redirect = "http://127.0.0.1/cb";
    let request = start(&srv, &client, redirect, "read write").await;
    let code = consent(&srv, &owner, &request, &ws).await;
    let access = text(&exchange(&srv, &client, &code, redirect, None).await["access_token"]);
    // The workspace wants every write approved: the assistant's change waits for a person.
    sqlx::query(
        "INSERT INTO ai_settings (workspace_id, confirm_writes, updated_by)
         SELECT $1::uuid, true, id FROM accounts LIMIT 1",
    )
    .bind(uuid::Uuid::parse_str(&ws).unwrap())
    .execute(&srv.state.pg)
    .await
    .unwrap();
    let call = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "create_issue", "arguments": {"team": "ENG", "title": "By sign-in"}}});
    let r = rpc(Some(access.clone()), call).await;
    assert_eq!(r.status(), 200);
    let answer: J = r.json().await.unwrap();
    let said = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    let said: J = serde_json::from_str(said).unwrap_or(J::Null);
    assert_eq!(said["status"], "waiting", "{answer}");
    let gated: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ai_tool_calls WHERE grant_id IS NOT NULL")
            .fetch_one(&srv.state.pg)
            .await
            .unwrap();
    assert_eq!(gated, 1);
    // Nothing was written yet.
    let found = ok(&srv, Method::GET, "/api/v1/issues?q=sign-in", &access, None).await;
    assert_eq!(found["total"], 0, "{found}");
    // A key still gets in as before.
    let agent = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{ws}/agents"),
        &owner.token,
        Some(json!({"name": "Bot"})),
    )
    .await;
    let r = rpc(Some(text(&agent["token"])), list).await;
    assert_eq!(r.status(), 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_platform_may_send_its_secret_in_the_body_and_join_scopes_with_commas(pool: PgPool) {
    let srv = serve(pool).await;
    let (owner, ws, _) = acme(&srv).await;
    let redirect = "https://zapier.example.test/return/";
    let (client, secret) =
        server::oauth::clients::register_ours(&srv.state, "Zapier", &[redirect.into()])
            .await
            .unwrap();
    let request = start(&srv, &client, redirect, "read,write,comment,webhooks").await;
    let code = consent(&srv, &owner, &request, &ws).await;
    // The secret and the verifier in the form, as a platform's declarative config sends them.
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect),
        ("code_verifier", VERIFIER),
        ("client_id", client.as_str()),
        ("client_secret", secret.as_str()),
    ];
    let (s, tokens) = token_call(&srv, &form, None).await;
    assert_eq!(s, 200, "{tokens}");
    assert_eq!(tokens["scope"], "read write comment webhooks");
    let access = text(&tokens["access_token"]);
    ok(&srv, Method::GET, "/api/v1/me", &access, None).await;
    // Refreshing needs the secret too, and rotates the refresh token.
    let again = [
        ("grant_type", "refresh_token"),
        ("refresh_token", tokens["refresh_token"].as_str().unwrap()),
        ("client_id", client.as_str()),
        ("client_secret", secret.as_str()),
    ];
    let (s, next) = token_call(&srv, &again, None).await;
    assert_eq!(s, 200, "{next}");
    assert_ne!(next["refresh_token"], tokens["refresh_token"]);
    let (s, _) = refresh(&srv, &client, &text(&next["refresh_token"])).await;
    assert_eq!(s, 401, "a confidential client's refresh needs its secret");
}

#[sqlx::test(migrations = "../../migrations")]
async fn refreshing_gives_an_assistant_no_new_write_allowance(pool: PgPool) {
    let srv = serve(pool).await;
    let (owner, ws, _) = acme(&srv).await;
    let (s, reg) = srv
        .call(
            Method::POST,
            "/oauth/register",
            None,
            Some(json!({"redirect_uris": ["http://127.0.0.1/cb"]})),
        )
        .await;
    assert_eq!(s, 201, "{reg}");
    let client = text(&reg["client_id"]);
    let redirect = "http://127.0.0.1/cb";
    let request = start(&srv, &client, redirect, "read write").await;
    let code = consent(&srv, &owner, &request, &ws).await;
    let first = exchange(&srv, &client, &code, redirect, None).await;
    let mut access = text(&first["access_token"]);
    let create = async |token: &str, title: String| {
        let body = Some(json!({"workspace": ws, "input": {"team": "ENG", "title": title}}));
        let path = "/api/v1/ai/tools/create_issue";
        ok(&srv, Method::POST, path, token, body).await
    };
    // Five rows an hour go without asking (`run_rows`).
    for n in 1..=5 {
        let said = create(&access, format!("Allowed {n}")).await;
        assert_eq!(said["status"], "done", "{said}");
    }
    let (s, next) = refresh(&srv, &client, &text(&first["refresh_token"])).await;
    assert_eq!(s, 200, "{next}");
    access = text(&next["access_token"]);
    let said = create(&access, "One more".into()).await;
    assert_eq!(said["status"], "waiting", "{said}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_address_cannot_fill_the_client_table(pool: PgPool) {
    let srv = serve(pool).await;
    for n in 0..25 {
        // Nothing listens there: each is a failed fetch, which is kept as a row.
        let client = format!("https://127.0.0.1:1/client/{n}");
        no_redirects()
            .get(format!("{}/oauth/authorize", srv.base))
            .query(&[("client_id", client.as_str())])
            .send()
            .await
            .unwrap();
    }
    let count = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM oauth_clients WHERE registration = 'metadata'",
        )
        .fetch_one(&srv.state.pg)
        .await
        .unwrap()
    };
    assert_eq!(count().await, 20);

    // A day later the clients nobody connected are forgotten.
    server::oauth::prune(&srv.state.pg).await.unwrap();
    assert_eq!(count().await, 20);
    sqlx::query("UPDATE oauth_clients SET fetched_at = now() - interval '2 days'")
        .execute(&srv.state.pg)
        .await
        .unwrap();
    server::oauth::prune(&srv.state.pg).await.unwrap();
    assert_eq!(count().await, 0);
}
