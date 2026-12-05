//! Connections without Temporal: the connect flow refuses what it should, the app's webhook
//! stores only what is signed, signals wait while Temporal is away, and the operator is told.
use crate::support;

use connectors::fake::{FakeGitHub, Pull};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::{Config, TemporalConfig};
use sqlx::PgPool;
use std::time::Instant;
use support::{Mailbox, Srv, server, text};
use uuid::Uuid;

const REPO: &str = "acme/app";

struct Rig {
    srv: Srv,
    mail: Mailbox,
    fake: FakeGitHub,
    owner: String,
    ws: String,
}

async fn rig(pool: PgPool, tweak: impl FnOnce(&mut Config)) -> Rig {
    let fake = FakeGitHub::start().await.unwrap();
    let settings = fake.settings();
    let (srv, mail) = server(pool, |c| {
        c.github_app = Some(settings);
        c.alert_email = Some("ops@example.test".into());
        tweak(c);
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws = text(&ws["id"]);
    Rig {
        srv,
        mail,
        fake,
        owner,
        ws,
    }
}

impl Rig {
    async fn admin(&self, method: Method, tail: &str, token: &str) -> (u16, J) {
        let path = format!("/workspaces/{}/integrations/github{tail}", self.ws);
        self.srv.call(method, &path, Some(token), None).await
    }

    /// Start a connect flow and answer the value that must come back.
    async fn begin(&self) -> String {
        let (s, j) = self.admin(Method::POST, "/connect", &self.owner).await;
        assert_eq!(s, 200, "{j}");
        let url = url::Url::parse(&text(&j["url"])).unwrap();
        let state = url.query_pairs().find(|(k, _)| k == "state").unwrap().1;
        state.into_owned()
    }

    /// The browser coming back from GitHub, signed in as `session` if given. Answers the status
    /// and where it is sent.
    async fn come_back(
        &self,
        session: Option<&str>,
        state: &str,
        code: &str,
        installation: u64,
    ) -> (u16, String) {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let mut request = http
            .get(format!(
                "{}/api/web/integrations/github/callback",
                self.srv.base
            ))
            .query(&[
                ("state", state),
                ("code", code),
                ("installation_id", &installation.to_string()),
                ("setup_action", "install"),
            ]);
        if let Some(session) = session {
            request = request.header("cookie", format!("tl_session={session}"));
        }
        let answer = request.send().await.unwrap();
        let to = answer
            .headers()
            .get("location")
            .and_then(|l| l.to_str().ok())
            .unwrap_or_default()
            .to_string();
        (answer.status().as_u16(), to)
    }

    async fn connect(&self) -> u64 {
        let id = self.fake.install("ada", "acme", &[REPO]);
        let state = self.begin().await;
        let code = self.fake.code_for("ada");
        let (s, to) = self.come_back(Some(&self.owner), &state, &code, id).await;
        assert_eq!(s, 303, "{to}");
        assert!(
            to.ends_with("/app/acme/settings/github?connected=acme"),
            "{to}"
        );
        id
    }

    async fn deliver(&self, event: &str, signature: &str, body: Vec<u8>) -> (u16, J) {
        let answer = self
            .srv
            .http
            .post(format!("{}/webhooks/github-app", self.srv.base))
            .header("content-type", "application/json")
            .header("x-github-event", event)
            .header("x-hub-signature-256", signature)
            .body(body)
            .send()
            .await
            .unwrap();
        (
            answer.status().as_u16(),
            answer.json().await.unwrap_or(J::Null),
        )
    }

    async fn count(&self, table: &str) -> i64 {
        let query = format!("SELECT count(*) FROM {table}");
        sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .fetch_one(&self.srv.state.pg)
            .await
            .unwrap()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_what_github_confirms_is_connected(pool: PgPool) {
    let rig = rig(pool, |_| {}).await;
    let mine = rig.fake.install("ada", "acme", &[REPO]);
    let theirs = rig.fake.install("mallory", "mallory", &["mallory/app"]);

    // Someone else's installation, named by the browser.
    let state = rig.begin().await;
    let code = rig.fake.code_for("ada");
    let (s, to) = rig.come_back(Some(&rig.owner), &state, &code, theirs).await;
    assert_eq!(s, 303);
    assert!(to.contains("/settings/github?problem="), "{to}");
    assert_eq!(rig.count("connections").await, 0);
    // The value was used up.
    let code = rig.fake.code_for("ada");
    let (s, _) = rig.come_back(Some(&rig.owner), &state, &code, mine).await;
    assert_eq!(s, 400);

    // Without a session, with a made-up value, or with another person's.
    let state = rig.begin().await;
    let (s, _) = rig.come_back(None, &state, "c", mine).await;
    assert_eq!(s, 401);
    let (s, _) = rig
        .come_back(Some(&rig.owner), "ghc_made_up", "c", mine)
        .await;
    assert_eq!(s, 400);
    let other = rig.srv.sign_in(&rig.mail, "eve@example.test").await;
    let code = rig.fake.code_for("ada");
    let (s, _) = rig.come_back(Some(&other), &state, &code, mine).await;
    assert_eq!(s, 400);
    // Someone who is no admin begins nothing and sees nothing.
    assert_eq!(rig.admin(Method::POST, "/connect", &other).await.0, 403);
    assert_eq!(rig.admin(Method::GET, "", &other).await.0, 403);
    assert_eq!(rig.count("connections").await, 0);

    // The right person with their own installation.
    let code = rig.fake.code_for("ada");
    let (s, to) = rig.come_back(Some(&rig.owner), &state, &code, mine).await;
    assert_eq!(s, 303, "{to}");
    let (s, status) = rig.admin(Method::GET, "", &rig.owner).await;
    assert_eq!(s, 200, "{status}");
    assert_eq!(status["configured"], true);
    assert_eq!(status["background"], false);
    assert_eq!(status["connections"][0]["account"], "acme");
    assert_eq!(status["connections"][0]["revoked"], false);
    assert_eq!(rig.count("workflow_outbox").await, 1);

    // Another workspace cannot take the same installation.
    let body = json!({"name": "Other", "slug": "other", "team_name": "Ops", "team_key": "OPS"});
    let (_, second) = rig
        .srv
        .call(Method::POST, "/workspaces", Some(&rig.owner), Some(body))
        .await;
    let first = rig.ws.clone();
    let rig = Rig {
        ws: text(&second["id"]),
        ..rig
    };
    let state = rig.begin().await;
    let code = rig.fake.code_for("ada");
    let (_, to) = rig.come_back(Some(&rig.owner), &state, &code, mine).await;
    assert!(to.contains("/app/other/settings/github?problem="), "{to}");
    assert_eq!(rig.count("connections").await, 1);

    // Disconnecting removes the app at GitHub and forgets the connection.
    let rig = Rig { ws: first, ..rig };
    let (_, status) = rig.admin(Method::GET, "", &rig.owner).await;
    let connection = text(&status["connections"][0]["id"]);
    let (s, j) = rig
        .admin(Method::DELETE, &format!("/{connection}"), &rig.owner)
        .await;
    assert_eq!(s, 200, "{j}");
    assert!(!rig.fake.installed(mine));
    assert_eq!(rig.count("connections").await, 0);
    let last: String =
        sqlx::query_scalar("SELECT signal FROM workflow_outbox ORDER BY id DESC LIMIT 1")
            .fetch_one(&rig.srv.state.pg)
            .await
            .unwrap();
    assert_eq!(last, "stop");
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_signed_deliveries_are_stored_and_each_once(pool: PgPool) {
    let rig = rig(pool, |_| {}).await;
    let id = rig.connect().await;
    rig.fake.put_pull(REPO, Pull::open(1, "ENG-1 start", "a"));
    let delivery = rig.fake.pull_delivery(id, REPO, 1, "opened");
    let before = rig.count("workflow_outbox").await;

    let (s, _) = rig
        .deliver(delivery.event, "sha256=00", delivery.body.clone())
        .await;
    assert_eq!(s, 401);
    let wrong = connectors::github::webhook::sign("another secret", &delivery.body);
    let (s, _) = rig
        .deliver(delivery.event, &wrong, delivery.body.clone())
        .await;
    assert_eq!(s, 401);
    assert_eq!(rig.count("connector_events").await, 0);
    assert_eq!(rig.count("workflow_outbox").await, before);
    // A stranger cannot blame a connection: nothing about it changed.
    let signed: Option<i64> =
        sqlx::query_scalar("SELECT (extract(epoch FROM signed_at))::bigint FROM connections")
            .fetch_one(&rig.srv.state.pg)
            .await
            .unwrap();
    assert_eq!(signed, None);

    // The operator hears of the wrong signatures once.
    let started = Instant::now();
    let told = server::integrations::alerts::check(&rig.srv.state, started)
        .await
        .unwrap();
    assert_eq!(told, 1);
    let mailed = rig.mail.next().await;
    assert_eq!(mailed.to, "ops@example.test");
    assert!(mailed.body.contains("wrong signature"), "{}", mailed.body);
    let again = server::integrations::alerts::check(&rig.srv.state, started)
        .await
        .unwrap();
    assert_eq!(again, 0);
    rig.mail.none().await;

    let send = || rig.deliver(delivery.event, &delivery.signature, delivery.body.clone());
    let (s, j) = send().await;
    assert_eq!((s, &j["accepted"]), (202, &json!(true)), "{j}");
    let (s, j) = send().await;
    assert_eq!((s, &j["duplicate"]), (202, &json!(true)), "{j}");
    assert_eq!(rig.count("connector_events").await, 1);
    assert_eq!(rig.count("workflow_outbox").await, before + 1);

    // An installation nobody connected is acknowledged and left.
    let stranger = rig.fake.install("mallory", "mallory", &["mallory/app"]);
    let other = rig.fake.installation_delivery(stranger, "deleted");
    let (s, j) = rig.deliver(other.event, &other.signature, other.body).await;
    assert_eq!(s, 202, "{j}");
    assert!(j["ignored"].is_string());

    // Removed on GitHub.
    let gone = rig.fake.installation_delivery(id, "deleted");
    let (s, j) = rig.deliver(gone.event, &gone.signature, gone.body).await;
    assert_eq!(s, 202, "{j}");
    let (_, status) = rig.admin(Method::GET, "", &rig.owner).await;
    assert_eq!(status["connections"][0]["revoked"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn signals_wait_while_temporal_is_away(pool: PgPool) {
    let rig = rig(pool, |c| {
        c.temporal = Some(TemporalConfig {
            address: "127.0.0.1:1".into(),
            namespace: "tracklet".into(),
            task_queue: "nobody".into(),
        });
    })
    .await;
    // The server serves, connects and takes deliveries as usual.
    let id = rig.connect().await;
    rig.fake.put_pull(REPO, Pull::open(1, "ENG-1 start", "a"));
    let delivery = rig.fake.pull_delivery(id, REPO, 1, "opened");
    let (s, _) = rig
        .deliver(delivery.event, &delivery.signature, delivery.body)
        .await;
    assert_eq!(s, 202);
    let st = &rig.srv.state;
    assert!(server::integrations::outbox::dispatch(st).await.is_err());
    let (kept, tried): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE attempts = 1 AND next_at > now()
             AND problem IS NOT NULL) FROM workflow_outbox",
    )
    .fetch_one(&st.pg)
    .await
    .unwrap();
    // The pass stops at the first failure; the rest were not tried.
    assert_eq!((kept, tried), (2, 1));

    // Old enough, it is a problem the operator hears of.
    sqlx::query("UPDATE workflow_outbox SET created_at = now() - interval '6 minutes'")
        .execute(&st.pg)
        .await
        .unwrap();
    let told = server::integrations::alerts::check(st, Instant::now())
        .await
        .unwrap();
    assert_eq!(told, 1);
    assert!(
        rig.mail
            .next()
            .await
            .body
            .contains("Temporal is not taking work")
    );
    let (_, status) = rig.admin(Method::GET, "", &rig.owner).await;
    assert!(status["delayed_since"].is_i64(), "{status}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_an_app_connections_are_off(pool: PgPool) {
    let rig = rig(pool, |c| c.github_app = None).await;
    let (_, status) = rig.admin(Method::GET, "", &rig.owner).await;
    assert_eq!(status["configured"], false);
    assert_eq!(rig.admin(Method::POST, "/connect", &rig.owner).await.0, 409);
    let (s, _) = rig.deliver("ping", "sha256=00", b"{}".to_vec()).await;
    assert_eq!(s, 404);
    let none = Uuid::nil();
    let (s, _) = rig
        .admin(Method::DELETE, &format!("/{none}"), &rig.owner)
        .await;
    assert_eq!(s, 404);
}
