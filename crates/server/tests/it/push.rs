//! Push notifications end to end (real Postgres) with a stand-in for the push services: which
//! phone hears of what, once, and until when.
use crate::support;

use async_trait::async_trait;
use parking_lot::Mutex;
use reqwest::{Method, header};
use serde_json::{Value as J, json};
use server::push::{Device, Message, Outcome, Platform, Sender};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

/// Records what it is asked to send, and answers as the test last said.
struct Fake {
    answer: Mutex<Outcome>,
    sent: Mutex<Vec<(String, Message)>>,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            answer: Mutex::new(Outcome::Delivered),
            sent: Mutex::default(),
        }
    }
}

#[async_trait]
impl Sender for Fake {
    fn serves(&self, platform: Platform) -> bool {
        platform == Platform::Ios
    }

    async fn send(&self, device: &Device, message: &Message) -> Outcome {
        let answer = self.answer.lock().clone();
        if answer == Outcome::Delivered {
            self.sent
                .lock()
                .push((device.token.clone(), message.clone()));
        }
        answer
    }
}

impl Fake {
    fn answer(&self, outcome: Outcome) {
        *self.answer.lock() = outcome;
    }

    fn take(&self) -> Vec<(String, Message)> {
        std::mem::take(&mut self.sent.lock())
    }
}

/// Late enough for what was just done to be told.
fn later() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    now.as_millis() as i64 + 10_000
}

/// An installed app's session.
async fn sign_in(srv: &Srv, email: &str) -> String {
    let answer = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email, "device": "A phone" }))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), 200);
    text(&answer.json::<J>().await.unwrap()["token"])
}

async fn web(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> (u16, J) {
    srv.call(method, &format!("/api/web{path}"), Some(token), body)
        .await
}

async fn ok(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> J {
    let (status, answer) = web(srv, method.clone(), path, token, body).await;
    assert_eq!(status, 200, "{method} {path}: {answer}");
    answer
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_phone_hears_once_of_what_its_person_has_not_read(pool: PgPool) {
    let (srv, _) = server(pool.clone(), |c| c.dev_auth = true).await;
    let ada = sign_in(&srv, "ada@push.test").await;
    let (status, made) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&ada),
            Some(json!({"name": "Acme", "slug": "acme", "team_key": "ACM", "team_name": "Acme"})),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let team = text(&made["team_id"]);
    let (status, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{ws}/invitations"),
            Some(&ada),
            Some(json!({ "email": "alan@push.test", "role": 1, "team_id": team })),
        )
        .await;
    assert_eq!(status, 200, "{invited}");
    let alan = sign_in(&srv, "alan@push.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&alan),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let base = format!("/workspaces/{ws}");
    let him =
        ok(&srv, Method::GET, &format!("{base}/directory"), &alan, None).await["me"]["user_id"]
            .clone();

    // The server has no keys, so it tells the app not to bother asking for permission.
    let state = ok(&srv, Method::GET, "/push", &alan, None).await;
    assert_eq!(
        (&state["available"], &state["registered"]),
        (&json!([]), &json!(false))
    );
    let (status, _) = web(
        &srv,
        Method::PUT,
        "/push",
        &alan,
        Some(json!({ "platform": "ios", "token": "not a token" })),
    )
    .await;
    assert_eq!(status, 400);
    let register = json!({ "platform": "ios", "token": "abc123" });
    ok(&srv, Method::PUT, "/push", &alan, Some(register.clone())).await;
    assert_eq!(
        ok(&srv, Method::GET, "/push", &alan, None).await["registered"],
        true
    );

    let assign = async |title: &str| {
        let made = ok(
            &srv,
            Method::POST,
            &format!("{base}/issues"),
            &ada,
            Some(json!({ "team_id": team, "title": title, "assignee_id": him })),
        )
        .await;
        assert_eq!(made["title"], title);
    };
    let st = srv.state.clone();
    let phone = Fake::default();
    let run = async |now: i64| server::push::run(&st, &phone, ws, now).await.unwrap();

    assign("For Alan").await;
    // There is a moment to see it on screen first.
    assert_eq!(run(later() - 10_000).await, 0);
    assert_eq!(run(later()).await, 1);
    let sent = phone.take();
    let (token, message) = &sent[0];
    assert_eq!(token, "abc123");
    assert_eq!(message.title, "ACM-1 For Alan");
    assert!(message.body.ends_with("assigned you"), "{}", message.body);
    assert!(
        message.url.ends_with("/app/acme/issue/ACM-1"),
        "{}",
        message.url
    );
    assert_eq!((message.badge, message.thread.as_str()), (1, "ACM-1"));
    assert_eq!(run(later()).await, 0, "once");

    // Read before the sender looked: nothing to tell.
    assign("Read at once").await;
    let inbox = ok(&srv, Method::GET, &format!("{base}/inbox"), &alan, None).await;
    let newest = text(&inbox["items"][0]["id"]);
    let read = Some(json!({ "read": true }));
    ok(
        &srv,
        Method::PUT,
        &format!("{base}/inbox/{newest}"),
        &alan,
        read,
    )
    .await;
    assert_eq!(run(later()).await, 0);

    // Only the kinds chosen; what passed meanwhile is not sent when they change back.
    let prefs = format!("{base}/push-preferences");
    ok(
        &srv,
        Method::PUT,
        &prefs,
        &alan,
        Some(json!({ "kinds": 2 })),
    )
    .await;
    assert_eq!(ok(&srv, Method::GET, &prefs, &alan, None).await["kinds"], 2);
    assign("Not a mention").await;
    assert_eq!(run(later()).await, 0);
    ok(
        &srv,
        Method::PUT,
        &prefs,
        &alan,
        Some(json!({ "kinds": i64::MAX })),
    )
    .await;
    assert_eq!(run(later()).await, 0);

    // A service that is away is tried again.
    assign("While Apple is away").await;
    phone.answer(Outcome::Retry("away".into()));
    assert_eq!(run(later()).await, 0);
    phone.answer(Outcome::Delivered);
    assert_eq!(run(later()).await, 1);
    assert_eq!(phone.take()[0].1.title, "ACM-4 While Apple is away");

    // A token no app answers to any more is forgotten.
    assign("To a phone that is gone").await;
    phone.answer(Outcome::Gone);
    assert_eq!(run(later()).await, 0);
    assert_eq!(
        ok(&srv, Method::GET, "/push", &alan, None).await["registered"],
        false
    );
    phone.answer(Outcome::Delivered);

    // The same phone signed in again takes its token over.
    ok(&srv, Method::PUT, "/push", &alan, Some(register.clone())).await;
    let again = sign_in(&srv, "alan@push.test").await;
    ok(&srv, Method::PUT, "/push", &again, Some(register.clone())).await;
    assert_eq!(
        ok(&srv, Method::GET, "/push", &alan, None).await["registered"],
        false
    );
    assign("To the new session").await;
    assert_eq!(run(later()).await, 1);
    phone.take();

    // Signing out ends delivery.
    let out = srv
        .http
        .post(format!("{}/api/web/auth/sign-out", srv.base))
        .header("x-tracklet-web", "1")
        .header(header::AUTHORIZATION, format!("Bearer {again}"))
        .send()
        .await
        .unwrap();
    assert_eq!(out.status(), 200);
    assign("After signing out").await;
    assert_eq!(run(later()).await, 0);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM push_devices")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
