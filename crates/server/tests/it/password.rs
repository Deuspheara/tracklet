//! An optional password (TRK-459, real Postgres): the mail code stays, weak ones are refused,
//! tries are limited, and two-step verification is still asked.
use crate::support;

use reqwest::Method;
use serde_json::{Value as J, json};
use server::vault::VaultKeys;
use sqlx::PgPool;
use support::*;

const KEY: &str = "1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const EMAIL: &str = "marie@pw.test";
const GOOD: &str = "a quiet heron at 5 past noon";

async fn web(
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

async fn serving(pool: PgPool) -> (Srv, Mailbox) {
    server(pool, |c| {
        c.vault_keys = Some(VaultKeys::parse(KEY).unwrap());
        c.auth_limits.verify_per_email = 6;
    })
    .await
}

/// The next sign-in mail's code, past the security mails.
async fn next_code(mail: &Mailbox) -> String {
    loop {
        let next = mail.next().await;
        let mut lines = next.body.lines().map(str::trim);
        if lines.any(|l| l.len() == 9 || (l.len() == 6 && l.parse::<u32>().is_ok())) {
            break next.code();
        }
    }
}

/// A session of an installed app, opened by a mailed code.
async fn by_mail(srv: &Srv, mail: &Mailbox) -> String {
    let body = json!({ "email": EMAIL, "app": "ios" });
    let (status, _) = web(srv, Method::POST, "/auth/email", None, Some(body)).await;
    assert_eq!(status, 200);
    let code = next_code(mail).await;
    let body = json!({ "email": EMAIL, "code": code, "device": "Phone" });
    let (status, body) = web(srv, Method::POST, "/auth/verify", None, Some(body)).await;
    assert_eq!(status, 200, "{body}");
    body["token"].as_str().unwrap().to_owned()
}

async fn by_password(srv: &Srv, password: &str) -> (u16, J) {
    let body = json!({ "email": EMAIL, "password": password, "device": "Laptop" });
    web(srv, Method::POST, "/auth/password", None, Some(body)).await
}

async fn set(srv: &Srv, token: &str, password: &str) -> (u16, J) {
    let body = json!({ "password": password });
    web(srv, Method::PUT, "/password", Some(token), Some(body)).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_password_is_optional_and_guarded(pool: PgPool) {
    let (srv, mail) = serving(pool).await;
    let mailed = by_mail(&srv, &mail).await;
    let (_, body) = web(&srv, Method::GET, "/password", Some(&mailed), None).await;
    assert_eq!(body["set"], false);

    for weak in ["elevenchars", "123456789012", "marie loves herons"] {
        assert_eq!(set(&srv, &mailed, weak).await.0, 400, "{weak}");
    }
    assert_eq!(set(&srv, &mailed, GOOD).await.0, 200);

    let body = json!({ "email": EMAIL, "app": "ios" });
    let (status, _) = web(&srv, Method::POST, "/auth/email", None, Some(body)).await;
    assert_eq!(status, 200);
    let code = next_code(&mail).await;

    let (status, body) = by_password(&srv, GOOD).await;
    assert_eq!(status, 200, "{body}");
    let waiting = json!({ "email": EMAIL, "code": code, "device": "Phone" });
    let (status, _) = web(&srv, Method::POST, "/auth/verify", None, Some(waiting)).await;
    assert_eq!(status, 400, "the code asked before is used up");
    let opened = body["token"].as_str().unwrap().to_owned();
    // A password cannot replace or remove itself.
    assert_eq!(set(&srv, &opened, "another long sentence 42").await.0, 403);
    let (status, _) = web(&srv, Method::POST, "/password/remove", Some(&opened), None).await;
    assert_eq!(status, 403);

    // The mail code still works, and a change ends what the old password opened.
    let mailed = by_mail(&srv, &mail).await;
    assert_eq!(set(&srv, &mailed, "another long sentence 42").await.0, 200);
    let (status, _) = web(&srv, Method::GET, "/password", Some(&opened), None).await;
    assert_eq!(status, 401);
    assert_eq!(by_password(&srv, GOOD).await.0, 400);

    let (status, _) = web(&srv, Method::POST, "/password/remove", Some(&mailed), None).await;
    assert_eq!(status, 200);
    assert_eq!(by_password(&srv, "another long sentence 42").await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn tries_are_limited_and_the_mail_code_stays(pool: PgPool) {
    let (srv, mail) = serving(pool).await;
    let mailed = by_mail(&srv, &mail).await;
    assert_eq!(set(&srv, &mailed, GOOD).await.0, 200);
    for _ in 0..6 {
        assert_eq!(by_password(&srv, "not the password at all").await.0, 400);
    }
    // Even the right one is now refused for a while; the mail code is not.
    assert_eq!(by_password(&srv, GOOD).await.0, 429);
    by_mail(&srv, &mail).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_step_verification_is_still_asked(pool: PgPool) {
    let (srv, mail) = serving(pool.clone()).await;
    let mailed = by_mail(&srv, &mail).await;
    assert_eq!(set(&srv, &mailed, GOOD).await.0, 200);
    // Turned on in the database: the codes themselves are the second-factor tests' matter.
    sqlx::query(
        "INSERT INTO account_totp (account_id, key_version, nonce, sealed, confirmed_at)
         SELECT id, 1, '\\x00'::bytea, '\\x00'::bytea, now() FROM accounts WHERE email = $1",
    )
    .bind(EMAIL)
    .execute(&pool)
    .await
    .unwrap();
    let (status, body) = by_password(&srv, GOOD).await;
    assert_eq!(status, 403, "{body}");
    assert!(body["second_factor"].is_string() && body["token"].is_null());
}
