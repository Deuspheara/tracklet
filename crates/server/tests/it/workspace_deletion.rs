//! Deleting a workspace with its only member (TRK-195, real Postgres and object store): nothing
//! of it is left in any table or under its prefixes, another workspace is untouched, its agents,
//! keys, connections, webhooks and live connections go; an attempt stopped part way hides it
//! everywhere and the next attempt finishes it; the operator's command says what would go and
//! refuses a shared workspace without `--force`. A provider that cannot be reached never blocks
//! it, and a deletion that fails keeps the account and asks for a new code.
//! Skips when the object store is down.
use crate::support;

use connectors::fake::gitlab::FakeGitLab;
use futures::TryStreamExt;
use model::*;
use object_store::{ObjectStore, path::Path as OPath};
use protocol::RejectReason;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::{Config, GitLabConfig, S3Config};
use server::erase_workspace::{Step, TABLES, erase_through};
use sqlx::PgPool;
use std::time::Duration;
use support::*;
use uuid::Uuid;

fn s3(c: &mut Config) {
    let var = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    c.s3 = Some(S3Config {
        endpoint: var("S3_ENDPOINT", "http://localhost:9000"),
        access_key: var("S3_ACCESS_KEY", "minioadmin"),
        secret_key: var("S3_SECRET_KEY", "minioadmin"),
        bucket: var("S3_BUCKET", "tracklet"),
    });
    c.stand_in = true;
    c.secret_key = Some("test-key-test-key-test-key-test-key".into());
}

/// The test's server, or `None` when the object store is down.
async fn start(pool: PgPool) -> Option<(Srv, Mailbox)> {
    start_with(pool, |_| {}).await
}

/// As `start`, with more settings.
async fn start_with(pool: PgPool, more: impl FnOnce(&mut Config)) -> Option<(Srv, Mailbox)> {
    let endpoint = std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://localhost:9000".into());
    let addr = endpoint.trim_start_matches("http://").to_string();
    if tokio::net::TcpStream::connect(&addr).await.is_err() {
        eprintln!("object store at {addr} is down; skipping");
        return None;
    }
    Some(
        server(pool, |c| {
            s3(c);
            more(c);
        })
        .await,
    )
}

/// A request of the installed apps: their session as a bearer token.
async fn app(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> (u16, J) {
    let mut r = srv
        .http
        .request(method, format!("{}/api/web{path}", srv.base))
        .header("x-tracklet-web", "1")
        .bearer_auth(token);
    if let Some(b) = body {
        r = r.json(&b);
    }
    let resp = r.send().await.unwrap();
    (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
}

/// Sign in as the phone app does: its session, which the app routes take.
async fn phone(srv: &Srv, mail: &Mailbox, email: &str) -> String {
    let body = json!({ "email": email, "app": "ios" });
    let asked = srv
        .http
        .post(format!("{}/api/web/auth/email", srv.base))
        .header("x-tracklet-web", "1")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(asked.status().as_u16(), 200);
    let code = mail.next().await.code();
    let body = json!({ "email": email, "code": code, "device": "phone" });
    let verified: J = srv
        .http
        .post(format!("{}/api/web/auth/verify", srv.base))
        .header("x-tracklet-web", "1")
        .json(&body)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    text(&verified["token"])
}

async fn ok(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> J {
    let (status, answer) = srv.call(method.clone(), path, Some(token), body).await;
    assert_eq!(status, 200, "{method} {path}: {answer}");
    answer
}

/// A workspace made by `token`, with an issue, a comment, an agent that wrote, a key, a webhook
/// and two files: its id.
async fn workspace(srv: &Srv, token: &str, slug: &str) -> Uuid {
    let body = json!({ "name": slug, "slug": slug, "team_name": "Eng", "team_key": "ENG" });
    let made = ok(srv, Method::POST, "/workspaces", token, Some(body)).await;
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let issue = ok(
        srv,
        Method::POST,
        "/api/v1/issues",
        token,
        Some(json!({ "workspace": ws, "team": "ENG", "title": format!("{slug}'s first") })),
    )
    .await;
    let body = json!({ "workspace": ws, "body": "a word" });
    ok(
        srv,
        Method::POST,
        "/api/v1/issues/ENG-1/comments",
        token,
        Some(body),
    )
    .await;
    let (_, agent) = server::operator::agent_token(&srv.state, slug, &format!("{slug} bot"))
        .await
        .unwrap();
    let body = json!({ "workspace": ws, "team": "ENG", "title": "by the bot" });
    ok(srv, Method::POST, "/api/v1/issues", &agent, Some(body)).await;
    let key = ok(
        srv,
        Method::POST,
        &format!("/workspaces/{ws}/tokens"),
        token,
        Some(json!({"name": "automation", "scopes": "read write webhooks"})),
    )
    .await;
    let body = json!({"url": "https://example.com/hook", "events": ["issue"]});
    ok(
        srv,
        Method::POST,
        "/api/v1/webhooks",
        &text(&key["token"]),
        Some(body),
    )
    .await;
    let blobs = srv.state.blobs.as_ref().unwrap();
    let issue = text(&issue["id"]);
    for key in [
        format!("attachments/{ws}/{issue}/{}-notes.txt", Uuid::now_v7()),
        format!("snapshots/{ws}/{ws}/1.bin"),
    ] {
        blobs.put(&key, b"bytes".to_vec()).await.unwrap();
    }
    ws
}

/// Connect the stand-in to `ws` as the person signed in with `session`: the connection's id.
async fn connect(srv: &Srv, ws: Uuid, session: &str) -> Uuid {
    let path = format!("/workspaces/{ws}/integrations/standin/connect");
    let began = ok(srv, Method::POST, &path, session, None).await;
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let back = http
        .get(text(&began["url"]))
        .header("cookie", format!("tl_session={session}"))
        .send()
        .await
        .unwrap();
    assert_eq!(back.status().as_u16(), 303);
    let path = format!("/workspaces/{ws}/integrations/standin");
    let status = ok(srv, Method::GET, &path, session, None).await;
    text(&status["connections"][0]["id"]).parse().unwrap()
}

/// The objects under the workspace's prefixes.
async fn files(srv: &Srv, ws: Uuid) -> usize {
    let blobs = srv.state.blobs.as_ref().unwrap();
    let mut n = 0;
    for prefix in [format!("attachments/{ws}"), format!("snapshots/{ws}")] {
        let found: Vec<_> = blobs
            .s3
            .list(Some(&OPath::from(prefix)))
            .try_collect()
            .await
            .unwrap();
        n += found.len();
    }
    n
}

/// Every column of every table that could name `ws`, with how many rows do.
async fn naming(pool: &PgPool, ws: Uuid) -> Vec<(String, i64)> {
    let columns: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT c.table_name::text, c.column_name::text, c.udt_name::text
         FROM information_schema.columns c JOIN information_schema.tables t
           ON t.table_schema = c.table_schema AND t.table_name = c.table_name
         WHERE c.table_schema = 'public' AND t.table_type = 'BASE TABLE'
           AND c.table_name NOT LIKE 'sync_actions_p%'
           AND c.udt_name IN ('uuid', '_uuid', 'text', 'varchar', 'jsonb', 'json')",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut found = vec![];
    for (table, column, kind) in columns {
        let test = match kind.as_str() {
            "uuid" => format!("\"{column}\" = $1"),
            "_uuid" => format!("$1 = ANY(\"{column}\")"),
            _ => format!("\"{column}\"::text ILIKE '%' || $1::text || '%'"),
        };
        // Names read from the catalog, quoted; the value is bound.
        let sql = format!("SELECT count(*) FROM \"{table}\" WHERE {test}");
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(ws)
            .fetch_one(pool)
            .await
            .unwrap();
        if n > 0 {
            found.push((format!("{table}.{column}"), n));
        }
    }
    found
}

async fn ask_code(srv: &Srv, mail: &Mailbox, token: &str) -> String {
    let (status, answer) = app(srv, Method::POST, "/account/deletion/code", token, None).await;
    assert_eq!(status, 200, "{answer}");
    mail.next().await.code()
}

async fn delete(srv: &Srv, token: &str, code: &str, ticked: &[Uuid]) -> (u16, J) {
    let body = json!({ "code": code, "delete_workspaces": ticked });
    app(srv, Method::POST, "/account/deletion", token, Some(body)).await
}

async fn tip(pool: &PgPool, ws: Uuid) -> i64 {
    sqlx::query_scalar("SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1")
        .bind(ws)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn count(pool: &PgPool, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_only_member_deletes_their_account_and_their_workspace_goes_with_it(pool: PgPool) {
    let Some((srv, mail)) = start(pool.clone()).await else {
        return;
    };
    let ada = phone(&srv, &mail, "ada@solo.test").await;
    let solo = workspace(&srv, &ada, "solo").await;
    let connection = connect(&srv, solo, &ada).await;
    let bob = srv.sign_in(&mail, "bob@kept.test").await;
    let kept = workspace(&srv, &bob, "kept").await;
    let kept_before = naming(&pool, kept).await;
    assert_eq!(files(&srv, kept).await, 2);
    assert_eq!(files(&srv, solo).await, 2);
    let solo_agent: Uuid = sqlx::query_scalar("SELECT id FROM accounts WHERE name = 'solo bot'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (_, agent_key) = server::operator::agent_token(&srv.state, "solo", "solo bot")
        .await
        .unwrap();
    let mut socket = srv.live_socket(solo, &ada, tip(&pool, solo).await).await;

    // The preview says it goes, and the server can do it now.
    let (status, preview) = app(&srv, Method::GET, "/account/deletion", &ada, None).await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["workspace_deletion_supported"], true);
    assert_eq!(preview["workspaces"][0]["outcome"], "deleted_with_you");
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, refused) = delete(&srv, &ada, &code, &[]).await;
    assert_eq!(
        (status, &refused["reason"]),
        (409, &json!("preview_changed"))
    );
    let (status, done) = delete(&srv, &ada, &code, &[solo]).await;
    assert_eq!(status, 200, "{done}");

    // Nothing of it is left, in any table or in object storage.
    assert_eq!(naming(&pool, solo).await, vec![]);
    assert_eq!(files(&srv, solo).await, 0);
    let slug: i64 = sqlx::query_scalar("SELECT count(*) FROM workspaces_index WHERE slug = 'solo'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(slug, 0, "the slug is free again");
    // Its agent and every key of it, and Ada's, are dead; her live connection was closed.
    let agents = "SELECT count(*) FROM accounts WHERE id = $1";
    assert_eq!(count(&pool, agents, solo_agent).await, 0);
    for token in [&agent_key, &ada] {
        let (status, _) = srv.call(Method::GET, "/me", Some(token), None).await;
        assert_eq!(status, 401);
    }
    assert!(
        socket
            .rejected_within(Duration::from_secs(5), RejectReason::Unauthorized)
            .await
    );
    // The connection was released and its sync told to stop.
    let stop = "SELECT count(*) FROM workflow_outbox WHERE signal = 'stop' AND input->>'connection' = $1::text";
    assert_eq!(count(&pool, stop, connection).await, 1);

    // Bob's workspace is as it was, files and all, and he still works in it.
    assert_eq!(naming(&pool, kept).await, kept_before);
    assert_eq!(files(&srv, kept).await, 2);
    let read = ok(
        &srv,
        Method::GET,
        &format!("/api/v1/issues/ENG-1?workspace={kept}"),
        &bob,
        None,
    )
    .await;
    assert_eq!(read["title"], "kept's first");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deletion_stopped_part_way_hides_it_and_the_next_attempt_finishes(pool: PgPool) {
    let Some((srv, mail)) = start(pool.clone()).await else {
        return;
    };
    let ada = phone(&srv, &mail, "ada@solo.test").await;
    let solo = workspace(&srv, &ada, "solo").await;
    let mut socket = srv.live_socket(solo, &ada, tip(&pool, solo).await).await;
    let (_, agent_key) = server::operator::agent_token(&srv.state, "solo", "solo bot")
        .await
        .unwrap();

    // An attempt that failed after the files, before the rows.
    erase_through(&srv.state, solo, Step::Files).await.unwrap();
    assert_eq!(files(&srv, solo).await, 0);
    assert!(!naming(&pool, solo).await.is_empty());
    // Meanwhile it is listed and opened nowhere, by her or by its agent, and her connection to
    // it was closed.
    assert!(
        socket
            .rejected_within(Duration::from_secs(5), RejectReason::Unauthorized)
            .await
    );
    let me = ok(&srv, Method::GET, "/me", &ada, None).await;
    assert_eq!(me["workspaces"], json!([]));
    let (_, session) = app(&srv, Method::GET, "/session", &ada, None).await;
    assert_eq!(session["workspaces"], json!([]));
    for token in [&ada, &agent_key] {
        let path = format!("/api/v1/issues/ENG-1?workspace={solo}");
        let (status, _) = srv.call(Method::GET, &path, Some(token), None).await;
        assert_eq!(status, 403, "v1");
    }
    // The app routes take no agent key anyway: hers is refused as a non-member.
    let path = format!("/workspaces/{solo}/directory");
    let (status, _) = app(&srv, Method::GET, &path, &ada, None).await;
    assert_eq!(status, 403, "web");
    // Running a step again changes nothing.
    erase_through(&srv.state, solo, Step::Files).await.unwrap();

    // Her deletion still offers it, finishes it first, then deletes her.
    let (_, preview) = app(&srv, Method::GET, "/account/deletion", &ada, None).await;
    assert_eq!(
        preview["workspaces"][0]["outcome"], "deleted_with_you",
        "{preview}"
    );
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, done) = delete(&srv, &ada, &code, &[solo]).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(naming(&pool, solo).await, vec![]);
    let ada_id: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM accounts WHERE email = 'ada@solo.test'")
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert_eq!(ada_id, None);
    // A finished deletion run again is done.
    erase_through(&srv.state, solo, Step::Done).await.unwrap();
}

/// An MCP tool called with `key`: the JSON-RPC answer.
async fn mcp(srv: &Srv, key: &str, tool: &str, arguments: J) -> J {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    let answer = srv
        .http
        .post(format!("{}/mcp", srv.base))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18")
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .unwrap();
    let said = answer.text().await.unwrap();
    serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"))
}

#[sqlx::test(migrations = "../../migrations")]
async fn once_the_door_is_closed_no_sync_key_or_assistant_gets_in(pool: PgPool) {
    let Some((srv, mail)) = start(pool.clone()).await else {
        return;
    };
    let ada = phone(&srv, &mail, "ada@solo.test").await;
    let solo = workspace(&srv, &ada, "solo").await;
    let (_, agent_key) = server::operator::agent_token(&srv.state, "solo", "solo bot")
        .await
        .unwrap();
    // Before: the agent reads the issue over MCP, and both sync live (the desktop app and an
    // agent's client).
    let read = mcp(&srv, &agent_key, "get_issue", json!({"issue": "ENG-1"})).await;
    assert!(read.to_string().contains("solo's first"), "{read}");
    let at = tip(&pool, solo).await;
    let mut desktop = srv.live_socket(solo, &ada, at).await;
    let mut agent_sync = srv.live_socket(solo, &agent_key, at).await;

    // An attempt that stopped right after closing the door.
    erase_through(&srv.state, solo, Step::Door).await.unwrap();
    assert_eq!(files(&srv, solo).await, 2, "nothing else was done yet");
    for socket in [&mut desktop, &mut agent_sync] {
        assert!(
            socket
                .rejected_within(Duration::from_secs(5), RejectReason::Unauthorized)
                .await
        );
    }
    for token in [&ada, &agent_key] {
        // Starting to sync again, and the public API.
        let path = format!("/sync/bootstrap?workspace={solo}");
        let (status, _) = srv.call(Method::GET, &path, Some(token), None).await;
        assert_eq!(status, 403, "sync");
        let path = format!("/api/v1/issues/ENG-1?workspace={solo}");
        let (status, _) = srv.call(Method::GET, &path, Some(token), None).await;
        assert_eq!(status, 403, "v1");
    }
    let read = mcp(&srv, &agent_key, "get_issue", json!({"issue": "ENG-1"})).await;
    let said = read.to_string();
    assert!(!said.contains("solo's first"), "{said}");
    assert!(said.contains("not a member"), "{said}");
    let me = ok(&srv, Method::GET, "/me", &ada, None).await;
    assert_eq!(me["workspaces"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_provider_that_cannot_be_reached_never_keeps_the_workspace(pool: PgPool) {
    let fake = FakeGitLab::start().await.unwrap();
    let url = fake.url.clone();
    let Some((srv, mail)) = start_with(pool.clone(), |c| {
        c.vault_keys = Some(
            server::vault::VaultKeys::parse("1:AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA=")
                .unwrap(),
        );
        c.gitlab = Some(GitLabConfig {
            url,
            client_id: connectors::fake::gitlab::CLIENT_ID.into(),
            client_secret: connectors::fake::gitlab::CLIENT_SECRET.into(),
            unsigned_hooks: false,
            token_url: None,
        });
    })
    .await
    else {
        return;
    };
    let ada = phone(&srv, &mail, "ada@solo.test").await;
    let solo = workspace(&srv, &ada, "solo").await;
    // Ada connects GitLab: its tokens are kept in the vault.
    let user = fake.user("ada");
    fake.project("acme/app", &[user]);
    let path = format!("/workspaces/{solo}/integrations/gitlab/connect");
    let began = ok(&srv, Method::POST, &path, &ada, None).await;
    let asked = text(&began["url"]);
    let state = url::Url::parse(&asked)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    let code = fake.code_for(user, &asked);
    let back = format!(
        "{}/api/web/integrations/gitlab/callback?state={state}&code={code}",
        srv.base
    );
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let answer = http
        .get(back)
        .header("cookie", format!("tl_session={ada}"))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status().as_u16(), 303);
    let tokens = "SELECT count(*) FROM connector_tokens t JOIN connections c ON c.id = t.connection_id WHERE c.workspace_id = $1";
    assert_eq!(count(&pool, tokens, solo).await, 1);

    // GitLab goes down for good.
    drop(fake);
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, done) = delete(&srv, &ada, &code, &[solo]).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(naming(&pool, solo).await, vec![]);
    let left = "SELECT count(*) FROM connector_tokens";
    let n: i64 = sqlx::query_scalar(left).fetch_one(&pool).await.unwrap();
    assert_eq!(n, 0, "its tokens went with it");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failed_deletion_keeps_the_account_and_asks_for_a_new_code(pool: PgPool) {
    let Some((srv, mail)) = start(pool.clone()).await else {
        return;
    };
    let ada = phone(&srv, &mail, "ada@solo.test").await;
    let solo = workspace(&srv, &ada, "solo").await;
    // Another deletion of the workspace holds it: this one fails.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("erase-workspace:{solo}"))
        .execute(&mut *held)
        .await
        .unwrap();
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, failed) = delete(&srv, &ada, &code, &[solo]).await;
    assert_eq!(status, 500, "{failed}");
    let said = text(&failed["error"]);
    assert!(
        said.contains("your account was kept") && said.contains("send a new code and try again"),
        "{said}"
    );
    held.rollback().await.unwrap();
    let (status, _) = app(&srv, Method::GET, "/session", &ada, None).await;
    assert_eq!(status, 200, "she is still signed in");
    // The used code is refused, saying to send a new one; a new code finishes it.
    let (status, refused) = delete(&srv, &ada, &code, &[solo]).await;
    assert_eq!((status, &refused["reason"]), (400, &json!("bad_code")));
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, done) = delete(&srv, &ada, &code, &[solo]).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(naming(&pool, solo).await, vec![]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_operator_sees_first_and_needs_force_for_a_shared_workspace(pool: PgPool) {
    let Some((srv, mail)) = start(pool.clone()).await else {
        return;
    };
    let ada = srv.sign_in(&mail, "ada@shared.test").await;
    let shared = workspace(&srv, &ada, "shared").await;
    let team: Uuid =
        sqlx::query_scalar("SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'")
            .bind(shared)
            .fetch_one(&pool)
            .await
            .unwrap();
    let body = json!({ "email": "alan@shared.test", "role": ROLE_MEMBER, "team_id": team });
    ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{shared}/invitations"),
        &ada,
        Some(body),
    )
    .await;
    let invited = mail.next().await.token("inv_");
    let alan = srv.sign_in(&mail, "alan@shared.test").await;
    let body = json!({ "token": invited });
    ok(&srv, Method::POST, "/invitations/accept", &alan, Some(body)).await;
    let before = naming(&pool, shared).await;

    let st = &srv.state;
    let refused = server::operator::erase_workspace(st, "shared", true, false).await;
    let refused = refused.err().unwrap().to_string();
    assert!(
        refused.contains("2 people") && refused.contains("--force"),
        "{refused}"
    );
    let dry = server::operator::erase_workspace(st, "shared", false, true)
        .await
        .unwrap();
    assert!(
        dry[0]
            .starts_with("shared (shared): 2 people, 1 agents of its own, 0 connections, 2 files"),
        "{dry:?}"
    );
    assert!(dry.iter().any(|l| l.starts_with("  entities: ")), "{dry:?}");
    assert_eq!(
        dry.last().unwrap(),
        "Nothing was changed. Run again with --apply."
    );
    assert_eq!(naming(&pool, shared).await, before);
    assert_eq!(files(&srv, shared).await, 2);

    let done = server::operator::erase_workspace(st, "shared", true, true)
        .await
        .unwrap();
    assert!(done.last().unwrap().starts_with("Deleted."), "{done:?}");
    assert_eq!(naming(&pool, shared).await, vec![]);
    // The people stay, members of nothing.
    let me = ok(&srv, Method::GET, "/me", &alan, None).await;
    assert_eq!(me["workspaces"], json!([]));
    let gone = server::operator::erase_workspace(st, "shared", false, false).await;
    assert!(
        gone.err()
            .unwrap()
            .to_string()
            .contains("no workspace shared")
    );
}

/// Every table naming a workspace is in `TABLES`, so that its rows go too.
#[sqlx::test(migrations = "../../migrations")]
async fn every_table_of_a_workspace_is_deleted(pool: PgPool) {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT c.table_name::text FROM information_schema.columns c
         JOIN information_schema.tables t
           ON t.table_schema = c.table_schema AND t.table_name = c.table_name
         WHERE c.table_schema = 'public' AND c.column_name = 'workspace_id'
           AND t.table_type = 'BASE TABLE' AND c.table_name NOT LIKE 'sync_actions_p%'
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let last = ["workspace_members", "workspaces_index"];
    let missing: Vec<&String> = tables
        .iter()
        .filter(|t| !TABLES.contains(&t.as_str()) && !last.contains(&t.as_str()))
        .collect();
    assert_eq!(
        missing,
        Vec::<&String>::new(),
        "add them to erase_workspace::TABLES"
    );
}
