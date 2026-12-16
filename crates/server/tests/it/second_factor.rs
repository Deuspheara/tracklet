//! Two-step verification (TRK-458, real Postgres): off, nothing changes; on, a mailed code is not
//! enough; codes work once and within limits. The authenticator app is played here.
use crate::support;

use aws_lc_rs::hmac;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::vault::VaultKeys;
use sqlx::PgPool;
use std::time::{SystemTime, UNIX_EPOCH};
use support::*;

pub(crate) const KEY: &str = "1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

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

async fn setting_up(pool: PgPool) -> (Srv, Mailbox) {
    server(pool, |c| {
        c.vault_keys = Some(VaultKeys::parse(KEY).unwrap());
        // These tests sign one account in many times in a row.
        c.auth_limits.mail_per_email = 100;
        c.auth_limits.mail_per_ip = 100;
        c.auth_limits.verify_per_email = 100;
        c.auth_limits.verify_per_ip = 100;
        c.auth_limits.digit_guesses_per_day = 100;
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

/// Sign in by mail from a phone.
async fn mailed_code(srv: &Srv, mail: &Mailbox, email: &str) -> (u16, J) {
    let body = json!({ "email": email, "app": "ios" });
    let (status, _) = web(srv, Method::POST, "/auth/email", None, Some(body)).await;
    assert_eq!(status, 200);
    let code = next_code(mail).await;
    let body = json!({ "email": email, "code": code, "device": "Phone" });
    web(srv, Method::POST, "/auth/verify", None, Some(body)).await
}

fn from_base32(text: &str) -> Vec<u8> {
    let (mut held, mut bits, mut out) = (0u32, 0, vec![]);
    for c in text.bytes() {
        let value = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
            .iter()
            .position(|&a| a == c)
            .unwrap();
        held = ((held << 5) | value as u32) & 0xffff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

/// The code the app shows `ahead` steps from now.
fn app_code(secret: &str, ahead: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &from_base32(secret));
    let tag = hmac::sign(&key, &(now / 30 + ahead).to_be_bytes());
    let tag = tag.as_ref();
    let at = usize::from(tag[19] & 0x0f);
    let word = u32::from_be_bytes(tag[at..at + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", word % 1_000_000)
}

/// Turn it on for the signed-in `token`: the secret, the code used and the recovery codes.
pub(crate) async fn turn_on(srv: &Srv, token: &str) -> (String, String, Vec<String>) {
    let (status, made) = web(srv, Method::POST, "/second-factor/setup", Some(token), None).await;
    assert_eq!(status, 200, "{made}");
    let secret = text(&made["secret"]);
    let code = app_code(&secret, 0);
    let body = json!({ "code": code });
    let (status, codes) = web(
        srv,
        Method::POST,
        "/second-factor/confirm",
        Some(token),
        Some(body),
    )
    .await;
    assert_eq!(status, 200, "{codes}");
    let codes = codes["codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    (secret, code, codes)
}

async fn finish(srv: &Srv, ticket: &str, code: &str) -> (u16, J) {
    let body = json!({ "second_factor": ticket, "code": code, "device": "Phone" });
    web(srv, Method::POST, "/auth/second-factor", None, Some(body)).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_mailed_code_is_no_longer_enough_once_it_is_on(pool: PgPool) {
    let (srv, mail) = setting_up(pool).await;
    let email = "ada@tracklet.test";
    let (status, session) = mailed_code(&srv, &mail, email).await;
    assert_eq!(status, 200, "{session}");
    let token = text(&session["token"]);
    let (secret, used, recovery) = turn_on(&srv, &token).await;
    assert_eq!(recovery.len(), 10);

    let (status, asked) = mailed_code(&srv, &mail, email).await;
    assert_eq!(status, 403, "{asked}");
    assert!(asked["token"].is_null());
    let ticket = text(&asked["second_factor"]);
    assert_eq!(
        finish(&srv, &ticket, &used).await.0,
        400,
        "a code works once"
    );
    let next = app_code(&secret, 1);
    let (status, opened) = finish(&srv, &ticket, &next).await;
    assert_eq!(status, 200, "{opened}");
    assert!(opened["token"].is_string());
    assert_eq!(
        finish(&srv, &ticket, &recovery[0]).await.0,
        400,
        "a spent ticket"
    );

    // A recovery code, typed loosely, once.
    let ticket = text(&mailed_code(&srv, &mail, email).await.1["second_factor"]);
    let typed = recovery[1].to_lowercase().replace('-', " ");
    assert_eq!(finish(&srv, &ticket, &typed).await.0, 200);
    let ticket = text(&mailed_code(&srv, &mail, email).await.1["second_factor"]);
    assert_eq!(finish(&srv, &ticket, &recovery[1]).await.0, 400);

    // The desktop's own route asks the same.
    let (_, _) = srv.request_link(email).await;
    let code = next_code(&mail).await;
    let body = json!({ "email": email, "code": code });
    let (status, asked) = srv
        .call(Method::POST, "/auth/verify", None, Some(body))
        .await;
    assert_eq!(status, 403, "{asked}");
    let body = json!({ "second_factor": asked["second_factor"], "code": recovery[2] });
    let (status, opened) = srv
        .call(Method::POST, "/auth/second-factor", None, Some(body))
        .await;
    assert_eq!(status, 200, "{opened}");
    assert!(opened["session_token"].is_string());

    // Turned off, the mail is enough again.
    let body = json!({ "code": recovery[3] });
    let (status, _) = web(
        &srv,
        Method::POST,
        "/second-factor/disable",
        Some(&token),
        Some(body),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mailed_code(&srv, &mail, email).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sign_in_allows_a_few_tries(pool: PgPool) {
    let (srv, mail) = setting_up(pool).await;
    let email = "ada@tracklet.test";
    let token = text(&mailed_code(&srv, &mail, email).await.1["token"]);
    let (_, _, recovery) = turn_on(&srv, &token).await;
    let ticket = text(&mailed_code(&srv, &mail, email).await.1["second_factor"]);
    for _ in 0..5 {
        assert_eq!(finish(&srv, &ticket, "AAAAA-AAAAA").await.0, 400);
    }
    assert_eq!(finish(&srv, &ticket, &recovery[0]).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_a_vault_it_is_not_offered(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let token = text(&mailed_code(&srv, &mail, "ada@tracklet.test").await.1["token"]);
    let (status, found) = web(&srv, Method::GET, "/second-factor", Some(&token), None).await;
    assert_eq!((status, &found["available"]), (200, &json!(false)));
    let (status, _) = web(
        &srv,
        Method::POST,
        "/second-factor/setup",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_operator_turning_it_off_is_mailed_to_the_person(pool: PgPool) {
    let (srv, mail) = setting_up(pool).await;
    let email = "ada@tracklet.test";
    let token = text(&mailed_code(&srv, &mail, email).await.1["token"]);
    turn_on(&srv, &token).await;
    let said = mail.next().await;
    assert!(said.body.contains("authenticator app"), "{}", said.body);

    let args = ["--disable-second-factor".to_string(), email.to_string()];
    server::operator::run(&srv.state, &args).await.unwrap();
    let said = mail.next().await;
    assert_eq!(said.to, email);
    assert!(said.body.contains("turned off"), "{}", said.body);
    assert_eq!(mailed_code(&srv, &mail, email).await.0, 200);
}
