//! Email sign-in end to end (real axum + Postgres + SMTP): codes and links work once, expire,
//! survive only a few guesses, are rate limited per email and address, do not reveal accounts;
//! sign-out closes the session everywhere; invitations work without the development login.
use crate::support;

use model::*;
use protocol::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::time::Duration;
use support::*;

#[sqlx::test(migrations = "../../migrations")]
async fn a_typed_code_signs_in_once(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let (status, body) = srv.request_link("  Ada@Example.com ").await;
    assert_eq!((status, body), (200, json!({ "sent": true })));
    let sent = mail.next().await;
    assert_eq!(sent.to, "ada@example.com");
    let (code, token) = (sent.code(), sent.token("ml_"));
    assert!(
        sent.body
            .contains(&format!("{}/auth/open#{token}", srv.base))
    );

    // Typed without the dash, in lower case.
    let typed = code.replace('-', "").to_lowercase();
    let session = srv.verify_code("ada@example.com", &typed).await;
    assert_eq!(session.0, 200, "{}", session.1);
    let tok = text(&session.1["session_token"]);
    let (s, me) = srv.call(Method::GET, "/me", Some(&tok), None).await;
    assert_eq!((s, me["email"].as_str()), (200, Some("ada@example.com")));

    // Single use: neither the code nor the link of that mail works again.
    assert_eq!(srv.verify_code("ada@example.com", &code).await.0, 400);
    assert_eq!(srv.verify_token(&token).await.0, 400);
    // Only hashes are stored.
    let stored: Vec<(Vec<u8>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT token_hash, code_hash FROM magic_links")
            .fetch_all(&pool)
            .await
            .unwrap();
    for (t, c) in stored {
        assert_eq!(t, server::state::hash_token(&token));
        assert_ne!(c.unwrap(), code.replace('-', "").into_bytes());
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_mail_asked_from_the_browser_links_to_the_browser_first(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let body = json!({ "email": "web@example.com", "client": "web" });
    let (s, j) = srv
        .call(Method::POST, "/auth/magic-link", None, Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let sent = mail.next().await;
    let token = sent.token("ml_");
    let link = format!("{}/auth/open?from=web#{token}", srv.base);
    assert!(sent.body.contains(&link), "{}", sent.body);
    // The same secret signs in, wherever the page sends it.
    assert_eq!(srv.verify_token(&token).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_phone_gets_six_digits_and_a_link_to_its_app(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let body = json!({ "email": "pho@example.com", "client": "ios" });
    let (s, j) = srv
        .call(Method::POST, "/auth/magic-link", None, Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let sent = mail.next().await;
    let (code, token) = (sent.code(), sent.token("ml_"));
    assert!(
        code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()),
        "{code}"
    );
    let link = format!("{}/auth/app#{token}&code={code}", srv.base);
    assert!(sent.body.contains(&link), "{}", sent.body);
    let session = srv.verify_code("pho@example.com", &code).await;
    assert_eq!(session.0, 200, "{}", session.1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn six_digit_guesses_are_also_limited_over_a_day(pool: PgPool) {
    let (srv, mail) = server(pool, |c| {
        c.auth_limits.digit_guesses_per_day = 2;
        c.auth_limits.verify_per_ip = 100;
    })
    .await;
    let body = json!({ "email": "gu@example.com", "client": "web" });
    srv.call(Method::POST, "/auth/magic-link", None, Some(body))
        .await;
    let sent = mail.next().await;
    let code = sent.code();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..2 {
        assert_eq!(srv.verify_code("gu@example.com", wrong).await.0, 400);
    }
    // The day's allowance is spent, even for the right code; the mail's link still works.
    assert_eq!(srv.verify_code("gu@example.com", &code).await.0, 429);
    assert_eq!(srv.verify_token(&sent.token("ml_")).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_app_files_exist_only_where_apps_are_named(pool: PgPool) {
    let (plain, _) = server(pool.clone(), |_| {}).await;
    let (named, _) = server(pool, |c| {
        c.apple_apps = vec!["TEAM123456.app.example".into()];
        c.android_apps = vec![("app.example".into(), vec!["AA:BB".into()])];
    })
    .await;
    for path in [
        "/.well-known/apple-app-site-association",
        "/.well-known/assetlinks.json",
    ] {
        assert_eq!(plain.call(Method::GET, path, None, None).await.0, 404);
        let (status, body) = named.call(Method::GET, path, None, None).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.to_string().contains("app.example"));
    }
    let page = reqwest::get(format!("{}/auth/app", plain.base))
        .await
        .unwrap();
    assert_eq!(page.status(), 200);
    assert!(page.headers().contains_key("content-security-policy"));
    assert!(page.text().await.unwrap().contains("Open Tracklet"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_link_is_previewed_then_spent_once_even_under_a_race(pool: PgPool) {
    let (srv, mail) = server(pool, |c| c.auth_limits.verify_per_ip = 100).await;
    srv.request_link("bo@example.com").await;
    let sent = mail.next().await;
    let (code, token) = (sent.code(), sent.token("ml_"));
    for _ in 0..2 {
        let (s, j) = srv
            .call(
                Method::POST,
                "/auth/peek",
                None,
                Some(json!({"token": token})),
            )
            .await;
        assert_eq!((s, j["email"].as_str()), (200, Some("bo@example.com")));
    }
    let results = futures::future::join_all((0..10).map(|_| srv.verify_token(&token))).await;
    assert_eq!(results.iter().filter(|r| r.0 == 200).count(), 1);
    assert!(results.iter().all(|r| r.0 == 200 || r.0 == 400));
    // The link also used up the code of the mail.
    assert_eq!(srv.verify_code("bo@example.com", &code).await.0, 400);
    let (s, _) = srv
        .call(
            Method::POST,
            "/auth/peek",
            None,
            Some(json!({"token": token})),
        )
        .await;
    assert_eq!(s, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn codes_and_links_expire(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    srv.request_link("cy@example.com").await;
    let sent = mail.next().await;
    sqlx::query("UPDATE magic_links SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    let (s, j) = srv.verify_code("cy@example.com", &sent.code()).await;
    assert_eq!(
        (s, j["error"].as_str()),
        (400, Some("invalid or expired code"))
    );
    assert_eq!(srv.verify_token(&sent.token("ml_")).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_survives_only_a_few_guesses_and_the_link_still_works(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    srv.request_link("di@example.com").await;
    let sent = mail.next().await;
    let code = sent.code();
    let wrong = if code == "AAAA-AAAA" {
        "BBBB-BBBB"
    } else {
        "AAAA-AAAA"
    };
    for _ in 0..server::signin::MAX_ATTEMPTS {
        assert_eq!(srv.verify_code("di@example.com", wrong).await.0, 400);
    }
    assert_eq!(srv.verify_code("di@example.com", &code).await.0, 400);
    assert_eq!(srv.verify_token(&sent.token("ml_")).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_works_only_for_its_address(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    srv.request_link("ed@example.com").await;
    let code = mail.next().await.code();
    srv.request_link("eve@example.com").await;
    mail.next().await;
    assert_eq!(srv.verify_code("eve@example.com", &code).await.0, 400);
    assert_eq!(srv.verify_code("ed@example.com", &code).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_newest_mails_stay_redeemable(pool: PgPool) {
    let (srv, mail) = server(pool, |c| c.auth_limits.mail_per_email = 10).await;
    let mut tokens = vec![];
    for _ in 0..4 {
        srv.request_link("fa@example.com").await;
        tokens.push(mail.next().await.token("ml_"));
    }
    assert_eq!(
        srv.verify_token(&tokens[0]).await.0,
        400,
        "the oldest is retired"
    );
    assert_eq!(srv.verify_token(&tokens[1]).await.0, 200);
    assert_eq!(
        srv.verify_token(&tokens[3]).await.0,
        400,
        "signing in retires the rest"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn mail_requests_are_limited_per_email_and_per_address(pool: PgPool) {
    let (srv, mail) = server(pool, |c| {
        c.auth_limits.mail_per_email = 2;
        c.auth_limits.mail_per_ip = 4;
        c.trusted_proxy_hops = 1;
    })
    .await;
    let ask = |email: &'static str, ip: &'static str| srv.request_link_from(email, ip);
    assert_eq!(ask("g@example.com", "198.51.100.1").await.0, 200);
    assert_eq!(ask("g@example.com", "198.51.100.2").await.0, 200);
    let (s, j) = ask("g@example.com", "198.51.100.3").await;
    assert_eq!(s, 429, "per email, from any address");
    assert!(j["error"].as_str().unwrap().contains("try again in"), "{j}");
    assert_eq!(ask("h@example.com", "198.51.100.1").await.0, 200);
    assert_eq!(ask("i@example.com", "198.51.100.1").await.0, 200);
    assert_eq!(ask("j@example.com", "198.51.100.1").await.0, 200);
    assert_eq!(
        ask("k@example.com", "198.51.100.1").await.0,
        429,
        "per address"
    );
    // A forged header left of the proxy's entry changes nothing.
    assert_eq!(
        ask("k@example.com", "203.0.113.9, 198.51.100.1").await.0,
        429
    );
    assert_eq!(ask("k@example.com", "198.51.100.4").await.0, 200);
    for _ in 0..6 {
        mail.next().await;
    }
    mail.none().await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn verification_is_limited_per_address(pool: PgPool) {
    let (srv, _mail) = server(pool, |c| c.auth_limits.verify_per_ip = 3).await;
    for _ in 0..3 {
        assert_eq!(srv.verify_token("ml_nope").await.0, 400);
    }
    assert_eq!(srv.verify_token("ml_nope").await.0, 429);
    let (s, _) = srv
        .call(
            Method::POST,
            "/auth/peek",
            None,
            Some(json!({"token": "ml_nope"})),
        )
        .await;
    assert_eq!(s, 429);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_closed_server_answers_strangers_and_members_alike(pool: PgPool) {
    let (srv, mail) = server(pool, |c| {
        c.signup_allowed = vec!["owner@example.com".into(), "@acme.test".into()];
    })
    .await;
    let known = srv.request_link("owner@example.com").await;
    let stranger = srv.request_link("stranger@example.com").await;
    assert_eq!(known, stranger, "same status and body");
    assert_eq!(mail.next().await.to, "owner@example.com");
    mail.none().await;
    srv.request_link("new@acme.test").await;
    assert_eq!(mail.next().await.to, "new@acme.test");
    let (s, _) = srv.request_link("not an address").await;
    assert_eq!(s, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_invited_person_signs_in_by_email_and_joins(pool: PgPool) {
    let (srv, mail) = server(pool, |c| {
        c.signup_allowed = vec!["owner@example.com".into()];
    })
    .await;
    let owner = srv.sign_in(&mail, "owner@example.com").await;
    let (s, ws) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&owner),
            Some(json!({"name": "Acme", "slug": "acme"})),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let (s, j) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", text(&ws["id"])),
            Some(&owner),
            Some(json!({"email": "Guest@example.com", "role": ROLE_MEMBER})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(
        j["token"],
        J::Null,
        "a production server does not return the code"
    );
    let invitation = mail.next().await;
    assert_eq!(invitation.to, "guest@example.com");
    let code = invitation.token("inv_");
    assert!(
        invitation
            .body
            .contains(&format!("{}/invite#{code}", srv.base))
    );
    assert!(
        invitation
            .body
            .contains(&format!("{}/invite#{code}", srv.base))
    );

    // Invited addresses may sign in although the server is closed to others.
    let guest = srv.sign_in(&mail, "guest@example.com").await;
    let (s, j) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&guest),
            Some(json!({ "token": code })),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let (_, me) = srv.call(Method::GET, "/me", Some(&guest), None).await;
    assert_eq!(me["workspaces"][0]["slug"], "acme");
    // A member may come back later, once the invitation is spent.
    srv.request_link("guest@example.com").await;
    assert_eq!(mail.next().await.to, "guest@example.com");
}

#[sqlx::test(migrations = "../../migrations")]
async fn sign_out_ends_the_session_and_its_connections(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let first = srv.sign_in(&mail, "owner@example.com").await;
    let second = srv.sign_in(&mail, "owner@example.com").await;
    let (s, ws) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&first),
            Some(json!({"name": "Acme", "slug": "acme"})),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: uuid::Uuid = text(&ws["id"]).parse().unwrap();
    let tip: i64 =
        sqlx::query_scalar("SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1")
            .bind(ws_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut socket = srv.live_socket(ws_id, &first, tip).await;

    let (s, j) = srv
        .call(Method::POST, "/auth/sign-out", Some(&first), None)
        .await;
    assert_eq!(s, 200, "{j}");
    assert!(
        socket
            .rejected_within(Duration::from_secs(5), RejectReason::Unauthorized)
            .await,
        "the open connection is closed"
    );
    assert_eq!(
        srv.call(Method::GET, "/me", Some(&first), None).await.0,
        401
    );
    assert_eq!(
        srv.call(Method::GET, "/me", Some(&second), None).await.0,
        200
    );

    // API tokens are revoked in Settings, not signed out.
    let (s, pat) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{ws_id}/tokens"),
            Some(&second),
            Some(json!({"name": "ci"})),
        )
        .await;
    assert_eq!(s, 200, "{pat}");
    let pat = text(&pat["token"]);
    let (s, _) = srv
        .call(Method::POST, "/auth/sign-out", Some(&pat), None)
        .await;
    assert_eq!(s, 403);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unreachable_mail_server_is_told_to_admins_only(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let owner = srv.sign_in(&mail, "owner@example.com").await;
    let (_, ws) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&owner),
            Some(json!({"name": "Acme", "slug": "acme"})),
        )
        .await;
    // The same database behind a server whose mail server is gone.
    let broken = replica(pool, |c| c.smtp.port = 1).await;
    let (s, j) = broken.request_link("someone@example.com").await;
    assert_eq!((s, j), (200, json!({ "sent": true })));
    let (s, j) = broken
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", text(&ws["id"])),
            Some(&owner),
            Some(json!({"email": "guest@example.com"})),
        )
        .await;
    assert_eq!(s, 502, "{j}");
    assert!(j["error"].as_str().unwrap().contains("copy its link"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_dev_login_is_off_and_link_pages_are_inert(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let (s, _) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({"email": "a@example.com"})),
        )
        .await;
    assert_eq!(s, 403);
    let icon = reqwest::get(format!("{}/brand/icon.png", srv.base))
        .await
        .unwrap();
    assert_eq!(icon.headers()["content-type"], "image/png");
    assert!(icon.bytes().await.unwrap().starts_with(b"\x89PNG"));
    for path in ["/auth/open", "/invite"] {
        let r = srv
            .http
            .get(format!("{}{path}", srv.base))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200, "{path}");
        let policy = r.headers()["content-security-policy"].to_str().unwrap();
        assert!(policy.contains("default-src 'none'") && policy.contains("sha256-"));
        // The page asks its own server whether the browser app is published beside it.
        assert!(policy.contains("connect-src 'self'"));
        assert_eq!(r.headers()["referrer-policy"], "no-referrer");
        let page = r.text().await.unwrap();
        assert!(page.contains("location.hash"));
        assert!(page.contains("Continue in the browser"));
    }
    mail.none().await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn expired_sign_in_data_is_pruned(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let tok = srv.sign_in(&mail, "old@example.com").await;
    for sql in [
        "UPDATE magic_links SET expires_at = now() - interval '2 days'",
        "UPDATE auth_throttle SET window_start = now() - interval '2 days'",
        "UPDATE api_tokens SET expires_at = now() - interval '1 second'",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    server::signin::prune(&pool).await.unwrap();
    for table in ["magic_links", "auth_throttle", "api_tokens"] {
        let n: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(n, 0, "{table}");
    }
    assert_eq!(srv.call(Method::GET, "/me", Some(&tok), None).await.0, 401);
}

/// The real binary, before it touches a database.
#[test]
fn the_binary_refuses_dev_auth_on_a_network_address() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_server"))
        .env_clear()
        .env("DEV_AUTH", "1")
        .env("BIND_ADDR", "0.0.0.0:0")
        .env("DATABASE_URL", "postgres://nobody@127.0.0.1:1/none")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("refusing to start: DEV_AUTH"), "{said}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_api_docs_are_there_for_anyone(pool: PgPool) {
    let (srv, _) = server(pool, |_| {}).await;
    let read = async |path: &str| {
        let r = srv.http.get(format!("{}{path}", srv.base)).send().await;
        let r = r.unwrap();
        assert_eq!(r.status().as_u16(), 200, "{path}");
        r.text().await.unwrap()
    };
    let page = read("/docs").await;
    assert!(page.contains("POST /api/v1/issues"), "{page}");
    assert!(page.contains("href=\"docs/openapi.json\""), "{page}");
    assert_eq!(
        read("/docs/openapi.json").await,
        server::api_doc::openapi_v1_json()
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_public_pages_are_published_once_someone_can_be_written_to(pool: PgPool) {
    let (silent, _) = server(pool.clone(), |_| {}).await;
    let (named, _) = server(pool, |c| {
        c.support_email = Some("help@example.test".into());
        c.operator_name = Some("Ada <& Sons>".into());
        c.backup_keep_days = Some(9);
        c.offsite_provider = Some("Far & Away".into());
    })
    .await;
    let read = async |srv: &Srv, path: &str| {
        let r = srv.http.get(format!("{}{path}", srv.base)).send().await;
        let r = r.unwrap();
        let policy = r.headers()["content-security-policy"].to_str().unwrap();
        assert!(policy.starts_with("default-src 'none'"), "{policy}");
        (r.status().as_u16(), r.text().await.unwrap())
    };
    for path in ["/privacy", "/support", "/account-deletion"] {
        let (status, page) = read(&silent, path).await;
        assert_eq!(status, 404, "{path}");
        assert!(page.contains("has not published"), "{page}");
        let (status, page) = read(&named, path).await;
        assert_eq!(status, 200, "{path}");
        assert!(page.contains("mailto:help@example.test"), "{page}");
        assert!(!page.contains("<& Sons>"), "{page}");
    }
    let (_, policy) = read(&named, "/privacy").await;
    assert!(policy.contains("Ada &lt;&amp; Sons&gt;"), "{policy}");
    assert!(policy.contains("deleted after 9 days"), "{policy}");
    assert!(
        policy.contains("backups are stored with Far &amp; Away"),
        "{policy}"
    );
    assert!(
        policy.contains("unless you turn off \u{201c}Send crash reports\u{201d}")
            && policy.contains("This server is not involved.")
            && policy.contains("The official Mac app does the same")
            && policy.contains("Preferences, under Privacy"),
        "{policy}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_sign_in_mail_is_in_the_language_of_the_request(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let sent = srv
        .http
        .post(format!("{}/auth/magic-link", srv.base))
        .header("accept-language", "fr-FR,fr;q=0.9,en;q=0.8")
        .json(&json!({ "email": "fr@example.com" }))
        .send()
        .await
        .unwrap();
    assert_eq!(sent.status(), 200);
    let sent = mail.next().await;
    assert!(
        sent.body.starts_with("Votre code de connexion Tracklet :"),
        "{}",
        sent.body
    );
    // The code is found and works as in an English mail.
    assert_eq!(srv.verify_code("fr@example.com", &sent.code()).await.0, 200);
}

/// Each invitation is a mail to someone who may not want it: an admin cannot send them forever.
#[sqlx::test(migrations = "../../migrations")]
async fn invitations_to_one_address_are_limited(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let owner = srv.sign_in(&mail, "ada@example.com").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let path = format!("/workspaces/{}/invitations", text(&ws["id"]));
    let invite = |email: &str| {
        let body = json!({ "email": email });
        srv.call(Method::POST, &path, Some(&owner), Some(body))
    };
    for _ in 0..5 {
        assert_eq!(invite("bob@example.com").await.0, 200);
        mail.next().await;
    }
    let (s, j) = invite("Bob@Example.com").await;
    assert_eq!(s, 429, "{j}");
    mail.none().await;
    // The invitation already sent still stands, and others can still be invited.
    let (s, listed) = srv.call(Method::GET, &path, Some(&owner), None).await;
    assert_eq!(s, 200, "{listed}");
    assert_eq!(listed["invitations"].as_array().unwrap().len(), 1);
    assert_eq!(invite("cleo@example.com").await.0, 200);
}
