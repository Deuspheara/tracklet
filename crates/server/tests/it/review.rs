//! The store reviewers' way in: a fixed code for one address, which reaches the review workspace
//! and nothing else.
use crate::support;

use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::{Config, ReviewConfig};
use sqlx::PgPool;
use support::*;

const REVIEWER: &str = "review@store.test";
const CODE: &str = "481920";

fn set_up(c: &mut Config) {
    c.review = Some(ReviewConfig {
        email: REVIEWER.into(),
        code: CODE.into(),
        workspace: "review-demo".into(),
    });
}

/// What a freshly installed app does with the code: the status and what it is answered.
async fn type_code(srv: &Srv, email: &str, code: &str) -> (u16, J) {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/verify", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email, "code": code, "device": "A reviewer's phone" }))
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(J::Null))
}

/// Someone signed in by mail, with a workspace of their own: their token and its id.
async fn someone(srv: &Srv, mail: &Mailbox) -> (String, String) {
    srv.request_link("ada@work.test").await;
    let sent = mail.next().await;
    let (status, session) = srv.verify_code("ada@work.test", &sent.code()).await;
    assert_eq!(status, 200, "{session}");
    let token = text(&session["session_token"]);
    let new =
        json!({ "name": "Real work", "slug": "real", "team_name": "Team", "team_key": "TEA" });
    let (status, made) = srv
        .call(Method::POST, "/workspaces", Some(&token), Some(new))
        .await;
    assert_eq!(status, 200, "{made}");
    (token, text(&made["id"]))
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_review_code_signs_in_without_mail_and_reaches_the_demo_alone(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), set_up).await;
    let (ada, real) = someone(&srv, &mail).await;
    // Not before the workspace is made.
    assert_eq!(type_code(&srv, REVIEWER, CODE).await.0, 403);
    let done = server::review::provision(&srv.state).await.unwrap();
    assert_eq!(done.len(), 3, "{done:?}");
    let again = server::review::provision(&srv.state).await.unwrap();
    assert_eq!(again, ["everything was there already"]);

    // A fresh install asks for a code, is mailed nothing, and types the fixed one.
    assert_eq!(srv.request_link(REVIEWER).await.0, 200);
    mail.none().await;
    assert_eq!(type_code(&srv, REVIEWER, "000001").await.0, 400);
    assert_eq!(type_code(&srv, "ada@work.test", CODE).await.0, 400);
    let (status, session) = type_code(&srv, " Review@Store.test ", CODE).await;
    assert_eq!(status, 200, "{session}");
    let token = text(&session["token"]);
    let slugs = |of: &J| -> Vec<String> {
        let all = of["workspaces"].as_array().unwrap();
        all.iter().map(|w| text(&w["slug"])).collect()
    };
    assert_eq!(slugs(&session), ["review-demo"]);
    let demo = text(&session["workspaces"][0]["id"]);
    let get = |path: String| {
        let token = token.clone();
        let srv = &srv;
        async move { srv.call(Method::GET, &path, Some(&token), None).await }
    };
    let (status, issues) = get(format!("/api/web/workspaces/{demo}/issues")).await;
    assert_eq!(status, 200, "{issues}");
    assert_eq!(issues["total"], 8, "{issues}");

    // Nothing of the other workspace, by any of the APIs.
    for path in [
        format!("/api/web/workspaces/{real}/directory"),
        format!("/api/web/workspaces/{real}/issues"),
        format!("/api/web/workspaces/{real}/events"),
        format!("/api/v1/issues?workspace={real}"),
        format!("/sync/bootstrap?workspace={real}"),
        format!("/workspaces/{real}/invitations"),
    ] {
        let (status, answer) = get(path.clone()).await;
        assert_eq!(status, 403, "{path}: {answer}");
    }
    // It makes and joins nothing, and keeps no key, even if invited.
    let (status, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{real}/invitations"),
            Some(&ada),
            Some(json!({ "email": REVIEWER })),
        )
        .await;
    assert_eq!(status, 200, "{invited}");
    let invitation: String = sqlx::query_scalar("SELECT email FROM invitations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(invitation, REVIEWER);
    for (path, body) in [
        (
            "/workspaces".to_string(),
            json!({ "name": "Mine", "slug": "mine" }),
        ),
        (
            "/invitations/accept".to_string(),
            json!({ "token": "anything" }),
        ),
        (
            format!("/workspaces/{demo}/tokens"),
            json!({ "name": "key" }),
        ),
        (
            format!("/workspaces/{demo}/agents"),
            json!({ "name": "agent" }),
        ),
        (
            format!("/workspaces/{demo}/invitations"),
            json!({ "email": "x@y.test" }),
        ),
    ] {
        let (status, answer) = srv
            .call(Method::POST, &path, Some(&token), Some(body))
            .await;
        assert_eq!(status, 403, "{path}: {answer}");
    }

    // Put into another workspace all the same: the session still sees the demo alone, and the
    // fixed code is refused.
    sqlx::query(
        "INSERT INTO workspace_members (workspace_id, account_id)
         SELECT $1::uuid, id FROM accounts WHERE email = $2",
    )
    .bind(&real)
    .bind(REVIEWER)
    .execute(&pool)
    .await
    .unwrap();
    let (_, now) = get("/api/web/session".into()).await;
    assert_eq!(slugs(&now), ["review-demo"]);
    let (_, me) = get("/me".into()).await;
    assert_eq!(slugs(&me), ["review-demo"]);
    assert_eq!(
        get(format!("/api/web/workspaces/{real}/issues")).await.0,
        403
    );
    assert_eq!(type_code(&srv, REVIEWER, CODE).await.0, 403);
    assert!(server::review::provision(&srv.state).await.is_err());

    // Turned off, the code is nothing and the sessions made with it end at the next start.
    let off = replica(pool.clone(), |_| {}).await;
    assert_eq!(type_code(&off, REVIEWER, CODE).await.0, 400);
    server::review::close(&srv.state).await.unwrap();
    assert_eq!(get("/api/web/session".into()).await.0, 200);
    server::review::close(&off.state).await.unwrap();
    assert_eq!(get("/api/web/session".into()).await.0, 401);
    // Nobody else is signed out.
    assert_eq!(srv.call(Method::GET, "/me", Some(&ada), None).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn guesses_at_the_review_code_are_limited(pool: PgPool) {
    let (srv, _mail) = server(pool, |c| {
        set_up(c);
        c.auth_limits.digit_guesses_per_day = 3;
    })
    .await;
    server::review::provision(&srv.state).await.unwrap();
    for wrong in ["000001", "000002", "000003"] {
        assert_eq!(type_code(&srv, REVIEWER, wrong).await.0, 400);
    }
    assert_eq!(type_code(&srv, REVIEWER, CODE).await.0, 429);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_or_address_in_use_is_not_taken_for_review(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |c| {
        set_up(c);
        c.review.as_mut().unwrap().workspace = "real".into();
    })
    .await;
    someone(&srv, &mail).await;
    assert!(server::review::provision(&srv.state).await.is_err());
    let (busy, _) = server(pool, |c| {
        set_up(c);
        c.review.as_mut().unwrap().email = "ada@work.test".into();
    })
    .await;
    assert!(server::review::provision(&busy.state).await.is_err());
}
