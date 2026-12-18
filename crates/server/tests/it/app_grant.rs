//! The desktop app signs in through the browser (TRK-457, real Postgres): a code for the app's
//! challenge, spent once, in time, with the secret, and only while the page's session lives.
use crate::support;

use aws_lc_rs::digest;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::*;

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";

fn challenge() -> String {
    B64.encode(digest::digest(&digest::SHA256, VERIFIER.as_bytes()))
}

/// A browser signed in by mail: its cookie.
async fn browser(srv: &Srv, mail: &Mailbox, email: &str) -> String {
    let post = |path: &str, body: J| {
        srv.http
            .post(format!("{}/api/web/auth/{path}", srv.base))
            .header("x-tracklet-web", "1")
            .json(&body)
            .send()
    };
    let asked = post("email", json!({ "email": email })).await.unwrap();
    assert_eq!(asked.status(), 200);
    let code = mail.next().await.code();
    let signed = post("verify", json!({ "email": email, "code": code }))
        .await
        .unwrap();
    let cookie = signed.headers()["set-cookie"].to_str().unwrap();
    cookie.split(';').next().unwrap().to_string()
}

async fn grant(srv: &Srv, header: (&str, &str), challenge: &str) -> (u16, J) {
    let answer = srv
        .http
        .request(Method::POST, format!("{}/api/web/app-grants", srv.base))
        .header("x-tracklet-web", "1")
        .header(header.0, header.1)
        .json(&json!({ "challenge": challenge }))
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(J::Null))
}

async fn code(srv: &Srv, cookie: &str) -> String {
    let (status, made) = grant(srv, ("cookie", cookie), &challenge()).await;
    assert_eq!(status, 200, "{made}");
    text(&made["code"])
}

async fn redeem(srv: &Srv, code: &str, verifier: &str) -> (u16, J) {
    let answer = srv
        .http
        .post(format!("{}/auth/app-grant", srv.base))
        .json(&json!({ "code": code, "verifier": verifier }))
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(J::Null))
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_opens_one_session_like_the_pages(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = browser(&srv, &mail, "ada@app.test").await;
    sqlx::query("UPDATE api_tokens SET authed_at = now() - interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();

    let made = code(&srv, &ada).await;
    let (status, session) = redeem(&srv, &made, VERIFIER).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["email"], "ada@app.test");
    assert!(text(&session["session_token"]).starts_with("sess_"));
    let same: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT (auth_method, authed_at)) FROM api_tokens WHERE kind = 'session'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(same, 1, "not newly signed in");
    assert_eq!(redeem(&srv, &made, VERIFIER).await.0, 400, "replayed");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_is_refused_without_the_secret_in_time_and_a_live_session(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = browser(&srv, &mail, "ada@app.test").await;

    let made = code(&srv, &ada).await;
    let wrong = "a".repeat(43);
    let (status, refused) = redeem(&srv, &made, &wrong).await;
    assert_eq!(status, 400);
    let spent = redeem(&srv, &made, VERIFIER).await;
    assert_eq!(spent, (400, refused.clone()), "one attempt, one answer");

    let late = code(&srv, &ada).await;
    sqlx::query("UPDATE app_grants SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(redeem(&srv, &late, VERIFIER).await, (400, refused.clone()));

    let orphan = code(&srv, &ada).await;
    sqlx::query("DELETE FROM api_tokens")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(redeem(&srv, &orphan, VERIFIER).await, (400, refused));
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_a_persons_browser_session_asks_for_a_code(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = browser(&srv, &mail, "ada@app.test").await;
    assert_eq!(grant(&srv, ("cookie", &ada), "short").await.0, 400);

    let token = ada.split_once('=').unwrap().1;
    for bearer in [format!("Bearer {token}"), "Bearer app_x".into()] {
        let (status, _) = grant(&srv, ("authorization", &bearer), &challenge()).await;
        assert!(status == 401 || status == 403, "{status}");
    }
    // The cookie is sent by the browser on its own: another site's page is turned away.
    let from = |origin: &str| {
        srv.http
            .post(format!("{}/api/web/app-grants", srv.base))
            .header("x-tracklet-web", "1")
            .header("cookie", &ada)
            .header("origin", origin)
            .json(&json!({ "challenge": challenge() }))
            .send()
    };
    let foreign = from("https://other.test").await.unwrap();
    assert_eq!(foreign.status(), 403);
    assert_eq!(from(&srv.base).await.unwrap().status(), 200);

    sqlx::query("UPDATE api_tokens SET kind = 'personal'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = grant(&srv, ("cookie", &ada), &challenge()).await;
    assert_eq!(status, 401, "an API key lets no app in");
}
