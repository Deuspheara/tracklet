//! The connector registry (ADR 0030): the list of connectors, the stand-in connected, listed and
//! read through the same routes as GitHub with no code of its own, and each team's choice of
//! resources, which narrows what GitHub's deliveries do to that team's issues.
use crate::support;

use hmac::{Hmac, KeyInit, Mac};
use model::*;
use protocol::Op;
use reqwest::Method;
use serde_json::{Value as J, json};
use sha2::Sha256;
use sqlx::PgPool;
use support::{Mailbox, Srv, server, text};
use sync_server::testkit::{system_ctx, tx};
use uuid::Uuid;

struct Rig {
    srv: Srv,
    mail: Mailbox,
    owner: String,
    me: Uuid,
    ws: Uuid,
    team: Uuid,
}

async fn rig(pool: PgPool, stand_in: bool) -> Rig {
    let (srv, mail) = server(pool, |c| {
        c.stand_in = stand_in;
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&owner), None).await;
    let slug = if stand_in { "acme" } else { "plain" };
    let body = json!({"name": "Acme", "slug": slug, "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    Rig {
        me: text(&me["id"]).parse().unwrap(),
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        mail,
        owner,
    }
}

impl Rig {
    async fn as_owner(&self, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let path = format!("/workspaces/{}{path}", self.ws);
        self.srv.call(method, &path, Some(&self.owner), body).await
    }

    /// The browser following the connector's address back to the server, signed in.
    async fn follow(&self, url: &str) -> (u16, String) {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let answer = http
            .get(url)
            .header("cookie", format!("tl_session={}", self.owner))
            .send()
            .await
            .unwrap();
        let to = answer
            .headers()
            .get("location")
            .and_then(|l| l.to_str().ok())
            .unwrap_or_default()
            .to_string();
        (answer.status().as_u16(), to)
    }

    async fn choose(&self, provider: &str, team: Uuid, resources: J) -> (u16, J) {
        let path = format!("/integrations/{provider}/teams/{team}/resources");
        let body = json!({ "resources": resources });
        self.as_owner(Method::PUT, &path, Some(body)).await
    }

    async fn system(&self, ops: Vec<Op>) {
        let st = &self.srv.state;
        let r = st
            .engine
            .mutate(&system_ctx(self.ws, Uuid::now_v7()), tx(ops))
            .await
            .unwrap();
        assert!(matches!(r, protocol::ServerMsg::Ack { .. }), "{r:?}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_list_shows_github_and_gitlab_always_and_the_stand_in_when_asked(pool: PgPool) {
    let rig = rig(pool.clone(), false).await;
    let (s, j) = rig.as_owner(Method::GET, "/connectors", None).await;
    assert_eq!(s, 200, "{j}");
    let ids: Vec<&str> = j["connectors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["connector"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["github", "gitlab", "sentry", "slack", "teams"]);
    // Slack, Sentry and Teams without their settings: known, not configured (ADR 0032, 0035).
    assert_eq!(j["connectors"][3]["configured"], false);
    assert_eq!(j["connectors"][4]["configured"], false);
    // GitLab without its settings: known, nothing it can do (ADR 0031).
    assert_eq!(j["connectors"][1]["configured"], false);
    assert_eq!(j["connectors"][1]["connector"]["sign_in"], "oauth");
    // Without the app: known, described, but nothing it can do here.
    let github = &j["connectors"][0];
    assert_eq!(github["configured"], false);
    assert_eq!(github["connector"]["abilities"], json!([]));
    assert_eq!(github["connector"]["resources"]["many"], "repositories");
    assert_eq!(github["connector"]["page"], "github");
    // An unknown connector has no routes.
    let (s, _) = rig.as_owner(Method::GET, "/integrations/nope", None).await;
    assert_eq!(s, 404);
    let (s, _) = rig
        .as_owner(Method::GET, "/integrations/standin", None)
        .await;
    assert_eq!(s, 404);
    // Neither GitHub without its app nor the stand-in takes deliveries.
    for provider in ["github", "gitlab", "standin", "nope"] {
        let url = format!("{}/webhooks/connectors/{provider}", rig.srv.base);
        let answer = rig.srv.http.post(url).body("{}").send().await.unwrap();
        assert_eq!(answer.status().as_u16(), 404, "{provider}");
    }

    let rig = self::rig(pool, true).await;
    let (_, j) = rig.as_owner(Method::GET, "/connectors", None).await;
    let standin = &j["connectors"][4];
    assert_eq!(standin["connector"]["id"], "standin");
    assert_eq!(standin["configured"], true);
    assert_eq!(
        standin["connector"]["abilities"],
        json!(["connect", "sync"])
    );
    assert_eq!(standin["connections"], 0);
    // Someone who is no admin sees nothing.
    let other = rig.srv.sign_in(&rig.mail, "eve@example.test").await;
    let path = format!("/workspaces/{}/connectors", rig.ws);
    let (s, _) = rig.srv.call(Method::GET, &path, Some(&other), None).await;
    assert_eq!(s, 403);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_stand_in_connects_lists_and_disconnects_through_the_shared_routes(pool: PgPool) {
    let rig = rig(pool, true).await;
    let (s, j) = rig
        .as_owner(Method::POST, "/integrations/standin/connect", None)
        .await;
    assert_eq!(s, 200, "{j}");
    let url = text(&j["url"]);
    assert!(
        url.contains("/api/web/integrations/standin/callback?"),
        "{url}"
    );

    // A value made for GitHub's flow does not come back through another connector.
    let parsed = url::Url::parse(&url).unwrap();
    let state = parsed
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    let (_, began) = rig
        .as_owner(Method::GET, "/integrations/github", None)
        .await;
    assert_eq!(began["connector"]["id"], "github");
    let wrong = format!(
        "{}/api/web/integrations/github/callback?state={state}&code=x&installation_id=1",
        rig.srv.base
    );
    // GitHub has no app on this server: refused before the value is touched.
    assert_eq!(rig.follow(&wrong).await.0, 409);

    let (s, to) = rig.follow(&url).await;
    assert_eq!(s, 303, "{to}");
    assert!(
        to.ends_with("/app/acme/settings/connections/standin?connected=Stand-in+account"),
        "{to}"
    );
    // The value was used up.
    assert_eq!(rig.follow(&url).await.0, 400);

    let (s, status) = rig
        .as_owner(Method::GET, "/integrations/standin", None)
        .await;
    assert_eq!(s, 200, "{status}");
    assert_eq!(status["configured"], true);
    assert_eq!(status["connector"]["name"], "Stand-in");
    assert_eq!(status["connections"][0]["account"], "Stand-in account");
    assert_eq!(status["teams"], json!([]));
    assert_eq!(status["choices"][0]["key"], "ENG");
    assert_eq!(status["choices"][0]["resources"], J::Null);
    let connection: Uuid = text(&status["connections"][0]["id"]).parse().unwrap();
    // The stand-in syncs: it was asked to, and nothing ran yet.
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM workflow_outbox")
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    assert_eq!(waiting, 1);

    // What the sync workflow does: the stand-in's resources become known.
    let st = &rig.srv.state;
    server::integrations::sync::reconcile(st, connection)
        .await
        .unwrap();
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/standin", None)
        .await;
    let all = json!(["alpha", "beta", "gamma"]);
    assert_eq!(status["connections"][0]["repositories"], all);
    assert_eq!(status["resources"], all);
    assert_eq!(status["connections"][0]["problem"], J::Null);

    // The GitHub page sees none of it.
    let (_, github) = rig
        .as_owner(Method::GET, "/integrations/github", None)
        .await;
    assert_eq!(github["connections"], json!([]));
    let (_, list) = rig.as_owner(Method::GET, "/connectors", None).await;
    assert_eq!(list["connectors"][4]["connections"], 1);

    // Disconnected through its own address only.
    let tail = format!("/integrations/github/{connection}");
    assert_eq!(rig.as_owner(Method::DELETE, &tail, None).await.0, 404);
    let tail = format!("/integrations/standin/{connection}");
    let (s, j) = rig.as_owner(Method::DELETE, &tail, None).await;
    assert_eq!(s, 200, "{j}");
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/standin", None)
        .await;
    assert_eq!(status["connections"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_team_chooses_among_resources_and_defaults_to_all(pool: PgPool) {
    let rig = rig(pool, true).await;
    let (s, j) = rig
        .choose("standin", rig.team, json!(["Alpha", " alpha ", "beta"]))
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["resources"], json!(["Alpha", "beta"]));
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/standin", None)
        .await;
    assert_eq!(status["choices"][0]["resources"], json!(["Alpha", "beta"]));
    assert_eq!(status["resources"], json!(["Alpha", "beta"]));
    // GitHub's choices are its own.
    let (_, github) = rig
        .as_owner(Method::GET, "/integrations/github", None)
        .await;
    assert_eq!(github["choices"][0]["resources"], J::Null);

    // Back to all.
    let (s, _) = rig.choose("standin", rig.team, J::Null).await;
    assert_eq!(s, 200);
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/standin", None)
        .await;
    assert_eq!(status["choices"][0]["resources"], J::Null);

    // What is refused.
    for bad in [
        json!("alpha"),
        json!([""]),
        json!([1]),
        json!(["x".repeat(201)]),
    ] {
        assert_eq!(rig.choose("standin", rig.team, bad).await.0, 400);
    }
    assert_eq!(
        rig.choose("standin", Uuid::now_v7(), json!([])).await.0,
        404
    );
    assert_eq!(rig.choose("nope", rig.team, json!([])).await.0, 404);
    let other = rig.srv.sign_in(&rig.mail, "eve@example.test").await;
    let path = format!(
        "/workspaces/{}/integrations/standin/teams/{}/resources",
        rig.ws, rig.team
    );
    let body = Some(json!({ "resources": [] }));
    let (s, _) = rig.srv.call(Method::PUT, &path, Some(&other), body).await;
    assert_eq!(s, 403);
}

fn sign(secret: &str, body: &[u8]) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    m.update(body);
    let hex: String = m
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256={hex}")
}

#[sqlx::test(migrations = "../../migrations")]
async fn github_links_only_the_repositories_a_team_chose(pool: PgPool) {
    let rig = rig(pool, false).await;
    // The older per-repository webhook, with the team's rule on.
    let (s, hook) = rig.as_owner(Method::POST, "/github", None).await;
    assert_eq!(s, 200, "{hook}");
    let path = text(&hook["webhook_url"])
        .split_once("/webhooks/")
        .map(|(_, p)| format!("/webhooks/{p}"))
        .unwrap();
    let secret = text(&hook["secret"]);
    let on = Some(json!({ "enabled": true }));
    let tail = format!("/github/teams/{}", rig.team);
    assert_eq!(rig.as_owner(Method::PUT, &tail, on).await.0, 200);
    let issue = Uuid::now_v7();
    let fields = sync_server::testkit::new_issue_fields(
        rig.team,
        Uuid::new_v5(&NS, format!("{}/state/1", rig.team).as_bytes()),
        rig.me,
        "An issue",
        "a0",
    );
    rig.system(vec![Op::Insert {
        model: ModelKind::Issue,
        id: issue,
        fields,
    }])
    .await;
    let deliver = |number: i64| {
        let body = json!({
            "action": "opened",
            "repository": {"full_name": "acme/app", "default_branch": "main"},
            "pull_request": {
                "number": number, "title": "ENG-1 work", "body": "",
                "state": "open", "draft": false, "merged": false, "merged_at": null,
                "updated_at": "2026-03-01T10:00:00Z",
                "head": {"ref": format!("work-{number}"), "repo": {"full_name": "acme/app"}},
            },
        })
        .to_string()
        .into_bytes();
        let signature = sign(&secret, &body);
        rig.srv
            .http
            .post(format!("{}{path}", rig.srv.base))
            .header("content-type", "application/json")
            .header("x-github-event", "pull_request")
            .header("x-hub-signature-256", signature)
            .body(body)
            .send()
    };

    // The team took another repository: nothing of acme/app reaches it.
    let (s, _) = rig.choose("github", rig.team, json!(["acme/other"])).await;
    assert_eq!(s, 200);
    let answer: J = deliver(1).await.unwrap().json().await.unwrap();
    assert_eq!(answer["linked"], 0, "{answer}");

    // Names compare without case.
    let (s, _) = rig.choose("github", rig.team, json!(["ACME/App"])).await;
    assert_eq!(s, 200);
    let answer: J = deliver(2).await.unwrap().json().await.unwrap();
    assert_eq!(answer["linked"], 1, "{answer}");

    // All again, the default.
    rig.choose("github", rig.team, J::Null).await;
    let answer: J = deliver(3).await.unwrap().json().await.unwrap();
    assert_eq!(answer["linked"], 1, "{answer}");
}
