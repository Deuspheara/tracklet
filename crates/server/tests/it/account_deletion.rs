//! Deleting my account from the apps and the browser (TRK-172, real Postgres): only with a fresh
//! code of its own purpose, from a person's session; nothing signs in as them afterwards; what
//! they wrote stays under "Deleted user"; no workspace is left without an owner.
use crate::support;
mod removed_member;
use model::*;
use protocol::{Op, RejectReason, ServerMsg};
use reqwest::{Method, header};
use serde_json::{Value as J, json};
use server::config::{Config, ReviewConfig};
use sqlx::PgPool;
use std::time::Duration;
use support::*;
use sync_server::{testkit::system_ctx, transaction};
use uuid::Uuid;

/// A request of the installed apps: their session as a bearer token.
async fn app(
    srv: &Srv,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<J>,
) -> (u16, J) {
    let mut r = srv
        .http
        .request(method, format!("{}/api/web{path}", srv.base))
        .header("x-tracklet-web", "1");
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    if let Some(b) = body {
        r = r.json(&b);
    }
    let resp = r.send().await.unwrap();
    (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
}

/// Ask for a sign-in mail as the iPhone app does: its code.
async fn sign_in_code(srv: &Srv, mail: &Mailbox, email: &str) -> String {
    let (status, _) = app(
        srv,
        Method::POST,
        "/auth/email",
        None,
        Some(json!({ "email": email, "app": "ios" })),
    )
    .await;
    assert_eq!(status, 200);
    mail.next().await.code()
}

/// Sign in from a phone called `device`: the app's session token.
async fn phone(srv: &Srv, mail: &Mailbox, email: &str, device: &str) -> String {
    let code = sign_in_code(srv, mail, email).await;
    let (status, session) = app(
        srv,
        Method::POST,
        "/auth/verify",
        None,
        Some(json!({ "email": email, "code": code, "device": device })),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    text(&session["token"])
}

async fn ok(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> J {
    let (status, answer) = srv.call(method.clone(), path, Some(token), body).await;
    assert_eq!(status, 200, "{method} {path}: {answer}");
    answer
}

/// A workspace made by `token`: its id and its team's.
async fn workspace(srv: &Srv, token: &str, slug: &str) -> (String, String) {
    let made = ok(
        srv,
        Method::POST,
        "/workspaces",
        token,
        Some(json!({ "name": slug, "slug": slug, "team_name": "Engineering", "team_key": "ENG" })),
    )
    .await;
    (text(&made["id"]), text(&made["team_id"]))
}

async fn join(
    srv: &Srv,
    mail: &Mailbox,
    owner: &str,
    ws: &str,
    team: &str,
    email: &str,
    member: &str,
) {
    ok(
        srv,
        Method::POST,
        &format!("/workspaces/{ws}/invitations"),
        owner,
        Some(json!({ "email": email, "role": ROLE_MEMBER, "team_id": team })),
    )
    .await;
    let token = mail.next().await.token("inv_");
    ok(
        srv,
        Method::POST,
        "/invitations/accept",
        member,
        Some(json!({ "token": token })),
    )
    .await;
}

async fn ask_code(srv: &Srv, mail: &Mailbox, token: &str) -> String {
    let (status, answer) = app(
        srv,
        Method::POST,
        "/account/deletion/code",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let sent = mail.next().await;
    assert!(
        sent.body.contains("delete your Tracklet account"),
        "{}",
        sent.body
    );
    // A code to type and nothing to follow.
    assert!(
        !sent.body.contains("ml_") && !sent.body.contains("/auth/"),
        "{}",
        sent.body
    );
    sent.code()
}

async fn delete(srv: &Srv, token: &str, code: &str, ticked: &[&str]) -> (u16, J) {
    app(
        srv,
        Method::POST,
        "/account/deletion",
        Some(token),
        Some(json!({ "code": code, "delete_workspaces": ticked })),
    )
    .await
}

async fn account_id(pool: &PgPool, email: &str) -> Option<Uuid> {
    sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1")
        .bind(email)
        .fetch_optional(pool)
        .await
        .unwrap()
}

/// Whether someone holds the deletion lock of the account of `email`. It is let go before every
/// answer, so a retry right after one never finds it held (TRK-227).
async fn deletion_locked(pool: &PgPool, email: &str) -> bool {
    let id = account_id(pool, email).await.unwrap();
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_locks, hashtextextended($1, 0) AS k
         WHERE locktype = 'advisory' AND objsubid = 1 AND granted
           AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
           AND classid::bigint = (k >> 32) & 4294967295 AND objid::bigint = k & 4294967295)",
    )
    .bind(format!("erase-account:{id}"))
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Every text column of every table, searched for `needle`: where it is still written.
async fn tables_naming(pool: &PgPool, needle: &str) -> Vec<String> {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND data_type IN ('text', 'character varying', 'jsonb', 'json')",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut found = vec![];
    for (table, column) in columns {
        let sql = format!("SELECT count(*) FROM \"{table}\" WHERE \"{column}\"::text ILIKE $1");
        // Names read from the catalog, quoted; the value is bound.
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(format!("%{needle}%"))
            .fetch_one(pool)
            .await
            .unwrap();
        if n > 0 {
            found.push(format!("{table}.{column}"));
        }
    }
    found
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_member_deletes_their_account_and_nothing_signs_in_as_them(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = phone(&srv, &mail, "ada@delete.test", "Ada's phone").await;
    let (ws, team) = workspace(&srv, &ada, "shared").await;
    let alan = phone(&srv, &mail, "alan@delete.test", "Alan's phone").await;
    join(&srv, &mail, &ada, &ws, &team, "alan@delete.test", &alan).await;
    let tablet = phone(&srv, &mail, "alan@delete.test", "Alan's tablet").await;
    let old_id = account_id(&pool, "alan@delete.test").await.unwrap();
    let issue = ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &alan,
        Some(json!({ "workspace": ws, "team": "ENG", "title": "Written by Alan" })),
    )
    .await;
    let identifier = text(&issue["identifier"]);
    ok(
        &srv,
        Method::POST,
        &format!("/api/v1/issues/{identifier}/comments"),
        &alan,
        Some(json!({ "workspace": ws, "body": "his words" })),
    )
    .await;

    // What would go and what stays.
    let (status, preview) = app(&srv, Method::GET, "/account/deletion", Some(&alan), None).await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["email"], "alan@delete.test");
    assert_eq!(preview["workspaces"][0]["outcome"], "leave");
    assert_eq!(preview["workspaces"][0]["other_members"], 1);
    assert_eq!(preview["goes"]["sessions"], 2);
    assert_eq!(preview["deleted_name"], "Deleted user");

    // A sign-in code does not delete, and a deletion code does not sign in.
    let sign_in = sign_in_code(&srv, &mail, "alan@delete.test").await;
    let (status, body) = delete(&srv, &alan, &sign_in, &[]).await;
    assert_eq!(
        (status, &body["reason"]),
        (400, &json!("bad_code")),
        "{body}"
    );
    let code = ask_code(&srv, &mail, &alan).await;
    let (status, _) = app(
        &srv,
        Method::POST,
        "/auth/verify",
        None,
        Some(json!({ "email": "alan@delete.test", "code": code, "device": "thief" })),
    )
    .await;
    assert_eq!(status, 400);
    let (status, _) = srv.verify_code("alan@delete.test", &code).await;
    assert_eq!(status, 400);

    // A live sync connection of his.
    let ws_id: Uuid = ws.parse().unwrap();
    let tip: i64 =
        sqlx::query_scalar("SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1")
            .bind(ws_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut socket = srv.live_socket(ws_id, &tablet, tip).await;

    let (status, done) = delete(&srv, &alan, &code, &[]).await;
    assert_eq!(status, 200, "{done}");
    assert!(
        socket
            .rejected_within(Duration::from_secs(5), RejectReason::Unauthorized)
            .await
    );
    for token in [&alan, &tablet] {
        let (status, _) = app(&srv, Method::GET, "/session", Some(token), None).await;
        assert_eq!(status, 401);
        let (status, _) = srv.call(Method::GET, "/me", Some(token), None).await;
        assert_eq!(status, 401);
    }
    assert_eq!(account_id(&pool, "alan@delete.test").await, None);

    // What he wrote stays, under no name.
    let read = ok(
        &srv,
        Method::GET,
        &format!("/api/v1/issues/{identifier}?workspace={ws}"),
        &ada,
        None,
    )
    .await;
    assert_eq!(read["title"], "Written by Alan");
    assert_eq!(read["comments"][0]["body"], "his words");
    assert_eq!(read["comments"][0]["author"], "Deleted user");

    // No table holds his address, nor do the workspace's rows.
    assert_eq!(
        tables_naming(&pool, "alan@delete.test").await,
        Vec::<String>::new()
    );
    let (_, held) = srv
        .state
        .store
        .everything(ws.parse().unwrap())
        .await
        .unwrap();
    for row in held {
        let said = format!("{:?}", row.fields);
        assert!(!said.contains("alan@delete.test"), "{said}");
    }

    // Signing in again makes a new, empty account: nothing of the old one comes back.
    let again = phone(&srv, &mail, "alan@delete.test", "Alan's new phone").await;
    let (status, session) = app(&srv, Method::GET, "/session", Some(&again), None).await;
    assert_eq!(status, 200, "{session}");
    assert_ne!(text(&session["account"]["id"]), old_id.to_string());
    assert_eq!(session["workspaces"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_a_persons_session_with_a_fresh_code_deletes(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = phone(&srv, &mail, "ada@delete.test", "Ada's phone").await;
    let (ws, team) = workspace(&srv, &ada, "keys").await;
    let alan = phone(&srv, &mail, "alan@delete.test", "Alan's phone").await;
    join(&srv, &mail, &ada, &ws, &team, "alan@delete.test", &alan).await;

    // A personal key is no session of the apps.
    let key = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{ws}/tokens"),
        &alan,
        Some(json!({ "name": "script" })),
    )
    .await;
    let key = text(&key["token"]);
    for (method, path) in [
        (Method::GET, "/account/deletion"),
        (Method::POST, "/account/deletion/code"),
    ] {
        let (status, _) = app(&srv, method, path, Some(&key), None).await;
        assert_eq!(status, 401, "{path}");
    }
    assert_eq!(delete(&srv, &key, "123456", &[]).await.0, 401);
    // Neither is a cookie without the app's header.
    let (status, _) = app(
        &srv,
        Method::POST,
        "/account/deletion",
        None,
        Some(json!({ "code": "1" })),
    )
    .await;
    assert_eq!(status, 401);

    // Wrong codes are counted; past the limit, even the right one is refused.
    let code = ask_code(&srv, &mail, &alan).await;
    let wrong = if code == "000000" { "000001" } else { "000000" };
    for _ in 0..5 {
        assert_eq!(delete(&srv, &alan, wrong, &[]).await.0, 400);
        assert!(!deletion_locked(&pool, "alan@delete.test").await);
    }
    let (status, body) = delete(&srv, &alan, &code, &[]).await;
    assert_eq!(
        (status, &body["reason"]),
        (400, &json!("bad_code")),
        "{body}"
    );

    // A newer code replaces the older one; an expired code is refused.
    let first = ask_code(&srv, &mail, &alan).await;
    let second = ask_code(&srv, &mail, &alan).await;
    if first != second {
        assert_eq!(delete(&srv, &alan, &first, &[]).await.0, 400);
    }
    sqlx::query(
        "UPDATE magic_links SET expires_at = now() - interval '1 minute' WHERE purpose = 'erase'",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(delete(&srv, &alan, &second, &[]).await.0, 400);
    assert!(account_id(&pool, "alan@delete.test").await.is_some());

    // A fresh one works.
    let code = ask_code(&srv, &mail, &alan).await;
    assert_eq!(delete(&srv, &alan, &code, &[]).await.0, 200);
    assert!(account_id(&pool, "alan@delete.test").await.is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_only_owner_hands_over_first_and_a_lone_workspace_goes_with_them(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = phone(&srv, &mail, "ada@delete.test", "Ada's phone").await;
    let (ws, team) = workspace(&srv, &ada, "owned").await;
    let alan = phone(&srv, &mail, "alan@delete.test", "Alan's phone").await;
    join(&srv, &mail, &ada, &ws, &team, "alan@delete.test", &alan).await;

    // Ada owns it alone, with Alan in it: she must hand it over, and the code survives refusals.
    let (_, preview) = app(&srv, Method::GET, "/account/deletion", Some(&ada), None).await;
    assert_eq!(preview["workspaces"][0]["outcome"], "handover_needed");
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, refused) = delete(&srv, &ada, &code, &[]).await;
    assert_eq!(status, 409, "{refused}");
    assert_eq!(refused["reason"], "handover_needed");
    assert_eq!(
        refused["preview"]["workspaces"][0]["outcome"],
        "handover_needed"
    );
    let (status, refused) = delete(&srv, &ada, &code, &[&ws]).await;
    assert_eq!(status, 409);
    assert_eq!(refused["reason"], "handover_needed");
    assert!(account_id(&pool, "ada@delete.test").await.is_some());

    // Alan is made owner; then she may go, and the workspace keeps an owner.
    let alan_id = account_id(&pool, "alan@delete.test").await.unwrap();
    let ada_id = account_id(&pool, "ada@delete.test").await.unwrap();
    let ws_id: Uuid = ws.parse().unwrap();
    let (_, rows) = srv.state.store.everything(ws_id).await.unwrap();
    let membership = rows
        .iter()
        .find(|r| {
            r.model == ModelKind::Membership
                && r.id_field("user_id") == Some(alan_id)
                && r.id_field("team_id").is_none()
        })
        .unwrap()
        .id;
    let promote = Op::Update {
        model: ModelKind::Membership,
        id: membership,
        fields: [("role".into(), Value::Int(ROLE_OWNER))]
            .into_iter()
            .collect(),
    };
    let done = srv
        .state
        .engine
        .mutate(&system_ctx(ws_id, ada_id), transaction(vec![promote]))
        .await;
    assert!(matches!(done, Ok(ServerMsg::Ack { .. })), "{done:?}");
    let (status, done) = delete(&srv, &ada, &code, &[]).await;
    assert_eq!(status, 200, "{done}");
    let (_, rows) = srv.state.store.everything(ws_id).await.unwrap();
    let owners: Vec<_> = rows
        .iter()
        .filter(|r| {
            r.model == ModelKind::Membership
                && r.id_field("team_id").is_none()
                && r.int("role") >= ROLE_OWNER
        })
        .filter_map(|r| r.id_field("user_id"))
        .collect();
    assert_eq!(owners, [alan_id]);

    // Alan's own workspace has nobody else: it goes with him, once he ticks it (TRK-195).
    let (solo, _) = workspace(&srv, &alan, "solo").await;
    let (_, preview) = app(&srv, Method::GET, "/account/deletion", Some(&alan), None).await;
    let outcome_of = |slug: &str| {
        preview["workspaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["slug"] == slug)
            .unwrap()["outcome"]
            .clone()
    };
    assert_eq!(outcome_of("solo"), "deleted_with_you");
    // Ada's account is gone, so he alone remains in "owned" too.
    assert_eq!(outcome_of("owned"), "deleted_with_you");
    assert_eq!(preview["workspace_deletion_supported"], true);
    let code = ask_code(&srv, &mail, &alan).await;
    let (status, refused) = delete(&srv, &alan, &code, &[&solo]).await;
    assert_eq!(status, 409);
    assert_eq!(refused["reason"], "preview_changed");
    let (status, done) = delete(&srv, &alan, &code, &[&solo, &ws]).await;
    assert_eq!(status, 200, "{done}");
    let (status, _) = app(&srv, Method::GET, "/session", Some(&alan), None).await;
    assert_eq!(status, 401);
    for gone in [&solo, &ws] {
        let left: i64 =
            sqlx::query_scalar("SELECT count(*) FROM entities WHERE workspace_id = $1::uuid")
                .bind(gone)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(left, 0);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_deletions_at_once_delete_once(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = phone(&srv, &mail, "ada@delete.test", "Ada's phone").await;
    let (ws, team) = workspace(&srv, &ada, "race").await;
    let alan = phone(&srv, &mail, "alan@delete.test", "Alan's phone").await;
    join(&srv, &mail, &ada, &ws, &team, "alan@delete.test", &alan).await;
    let code = ask_code(&srv, &mail, &alan).await;
    let (a, b) = tokio::join!(
        delete(&srv, &alan, &code, &[]),
        delete(&srv, &alan, &code, &[])
    );
    let statuses = [a.0, b.0];
    assert_eq!(
        statuses.iter().filter(|s| **s == 200).count(),
        1,
        "{a:?} {b:?}"
    );
    assert!(
        statuses.iter().all(|s| [200, 400, 401, 409].contains(s)),
        "{a:?} {b:?}"
    );
    assert!(account_id(&pool, "alan@delete.test").await.is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_browser_is_signed_out_by_its_cookie(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = phone(&srv, &mail, "ada@delete.test", "Ada's phone").await;
    let (ws, team) = workspace(&srv, &ada, "web").await;
    // A browser signs in with a cookie.
    let code = {
        let (status, _) = app(
            &srv,
            Method::POST,
            "/auth/email",
            None,
            Some(json!({ "email": "alan@delete.test" })),
        )
        .await;
        assert_eq!(status, 200);
        mail.next().await.code()
    };
    let r = srv
        .http
        .post(format!("{}/api/web/auth/verify", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": "alan@delete.test", "code": code }))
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
    join(&srv, &mail, &ada, &ws, &team, "alan@delete.test", &token).await;
    let browser = |method: Method, path: &str| {
        srv.http
            .request(method, format!("{}/api/web{path}", srv.base))
            .header(header::COOKIE, &cookie)
    };
    // A write with the cookie alone is refused: it needs the app's header.
    let r = browser(Method::POST, "/account/deletion/code")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    let r = browser(Method::POST, "/account/deletion/code")
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let code = mail.next().await.code();
    let r = browser(Method::POST, "/account/deletion")
        .header("x-tracklet-web", "1")
        .json(&json!({ "code": code }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let cleared = r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        cleared.starts_with("tl_session=;") && cleared.contains("Max-Age=0"),
        "{cleared}"
    );
    let r = browser(Method::GET, "/session").send().await.unwrap();
    assert_eq!(r.status(), 401);
}

const REVIEWER: &str = "review@store.test";
const REVIEW_CODE: &str = "481920";

fn review(c: &mut Config) {
    c.review = Some(ReviewConfig {
        email: REVIEWER.into(),
        code: REVIEW_CODE.into(),
        workspace: "review-demo".into(),
    });
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_store_reviewer_deletes_with_the_fixed_code_and_can_come_back(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), review).await;
    server::review::provision(&srv.state).await.unwrap();
    let enter = || async {
        let (status, session) = app(
            &srv,
            Method::POST,
            "/auth/verify",
            None,
            Some(json!({ "email": REVIEWER, "code": REVIEW_CODE, "device": "Reviewer's phone" })),
        )
        .await;
        assert_eq!(status, 200, "{session}");
        text(&session["token"])
    };
    let token = enter().await;
    let (_, preview) = app(&srv, Method::GET, "/account/deletion", Some(&token), None).await;
    assert_eq!(preview["workspaces"][0]["outcome"], "leave", "{preview}");
    let (status, _) = app(
        &srv,
        Method::POST,
        "/account/deletion/code",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, 200);
    mail.none().await;
    assert_eq!(delete(&srv, &token, "000001", &[]).await.0, 400);
    let (status, done) = delete(&srv, &token, REVIEW_CODE, &[]).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(
        app(&srv, Method::GET, "/session", Some(&token), None)
            .await
            .0,
        401
    );

    // The next reviewer finds the demo again.
    let token = enter().await;
    let (_, session) = app(&srv, Method::GET, "/session", Some(&token), None).await;
    assert_eq!(session["workspaces"][0]["slug"], "review-demo", "{session}");
}

/// While the account is being erased, its preview and code requests answer as the account does
/// before (200) or after (401): never 500. The reviewers' account, whose fixed code a new code
/// request does not replace. The narrowest window (the account read, then erased before it is
/// planned) is not forced here; `plan_of` answers 401 for it too.
#[sqlx::test(migrations = "../../migrations")]
async fn reading_during_a_deletion_answers_200_or_401(pool: PgPool) {
    let (srv, _mail) = server(pool.clone(), review).await;
    server::review::provision(&srv.state).await.unwrap();
    let (status, session) = app(
        &srv,
        Method::POST,
        "/auth/verify",
        None,
        Some(json!({ "email": REVIEWER, "code": REVIEW_CODE, "device": "Reviewer's phone" })),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    let token = text(&session["token"]);
    let reads = (0..30).map(|i| {
        let (method, path) = if i % 2 == 0 {
            (Method::GET, "/account/deletion")
        } else {
            (Method::POST, "/account/deletion/code")
        };
        app(&srv, method, path, Some(&token), None)
    });
    let (deleted, reads) = tokio::join!(
        delete(&srv, &token, REVIEW_CODE, &[]),
        futures::future::join_all(reads)
    );
    assert_eq!(deleted.0, 200, "{deleted:?}");
    for (status, body) in &reads {
        // 429: past the code mails' limit, which is not what this tests.
        assert!([200, 401, 429].contains(status), "{status} {body}");
    }
}
