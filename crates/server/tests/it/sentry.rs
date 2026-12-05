//! Sentry through the registry, against the stand-in (ADR 0032): installing starts in Tracklet and
//! is verified only once kept; tokens are renewed with a signed assertion; Sentry's people reach
//! only teams that took the project; create is idempotent; statuses follow both ways from what
//! Sentry says now, never from a delivery; an uninstall in Sentry releases the connection.
use crate::support;

use connectors::fake::sentry::{CLIENT_ID, CLIENT_SECRET, FakeSentry, SLUG};
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::SentryConfig;
use sqlx::PgPool;
use support::{Srv, server, text};
use sync_server::Store;
use uuid::Uuid;

const VAULT: &str = "1:AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA=";
const ORG: &str = "acme-org";

struct Rig {
    srv: Srv,
    fake: FakeSentry,
    owner: String,
    ws: Uuid,
    team: Uuid,
}

async fn rig(pool: PgPool) -> Rig {
    let fake = FakeSentry::start().await.unwrap();
    let url = fake.url.clone();
    let (srv, mail) = server(pool, |c| {
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
        c.vault_keys = Some(server::vault::VaultKeys::parse(VAULT).unwrap());
        c.sentry = Some(SentryConfig {
            url: url.clone(),
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            slug: SLUG.into(),
            link_url: Some("https://sentry.example.test".into()),
            regions: vec![format!("{url}/us"), format!("{url}/de")],
        });
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    fake.project("api");
    fake.project("web");
    Rig {
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        fake,
        owner,
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

impl Rig {
    async fn as_owner(&self, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let path = format!("/workspaces/{}{path}", self.ws);
        self.srv.call(method, &path, Some(&self.owner), body).await
    }

    /// Start installing from Tracklet, and come back with what Sentry sends.
    async fn come_back(&self, org_claimed: &str) -> (String, String) {
        let (s, j) = self
            .as_owner(Method::POST, "/integrations/sentry/connect", None)
            .await;
        assert_eq!(s, 200, "{j}");
        let url = text(&j["url"]);
        assert!(
            url.contains(&format!("/sentry-apps/{SLUG}/external-install/")),
            "{url}"
        );
        let state = url::Url::parse(&url)
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        let (uuid, code) = self.fake.install(ORG);
        let back = format!(
            "{}/api/web/integrations/sentry/callback?state={state}&code={code}&installationId={uuid}&orgSlug={org_claimed}",
            self.srv.base
        );
        let answer = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap()
            .get(back)
            .header("cookie", format!("tl_session={}", self.owner))
            .send()
            .await
            .unwrap();
        (
            uuid,
            answer.headers()["location"].to_str().unwrap().to_string(),
        )
    }

    async fn send(
        &self,
        path: &str,
        (headers, body): (Vec<(String, String)>, Vec<u8>),
    ) -> (u16, J) {
        let mut r = self.srv.http.post(format!("{}{path}", self.srv.base));
        for (k, v) in headers {
            r = r.header(k, v);
        }
        let answer = r.body(body).send().await.unwrap();
        let status = answer.status().as_u16();
        (status, answer.json().await.unwrap_or(J::Null))
    }

    async fn state_of(&self, identifier: &str) -> String {
        let (_, j) = self
            .srv
            .call(
                Method::GET,
                &format!("/api/v1/issues/{identifier}?workspace={}", self.ws),
                Some(&self.owner),
                None,
            )
            .await;
        text(&j["state"]["name"])
    }

    async fn move_to(&self, identifier: &str, state: &str) {
        let (s, j) = self
            .srv
            .call(
                Method::PATCH,
                &format!("/api/v1/issues/{identifier}"),
                Some(&self.owner),
                Some(json!({"workspace": self.ws, "state": state})),
            )
            .await;
        assert_eq!(s, 200, "{j}");
    }

    async fn links(&self, issue: Uuid) -> Vec<Row> {
        self.srv
            .state
            .store
            .by_index(self.ws, ModelKind::ExternalLink, "issue_id", issue)
            .await
            .unwrap()
    }

    /// Let the outgoing pipeline queue and send what changed.
    async fn tell(&self) {
        server::outgoing::run(&self.srv.state, now_ms() + 1_000)
            .await
            .unwrap();
        server::outgoing::run(&self.srv.state, now_ms() + 2_000)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn sentry_reaches_only_teams_that_took_its_projects(pool: PgPool) {
    let r = rig(pool.clone()).await;
    // The organisation the browser names must be the one the token reaches.
    let (forged, to) = r.come_back("someone-else").await;
    assert!(to.contains("problem="), "{to}");
    assert!(!r.fake.verified(&forged));
    let (uuid, to) = r.come_back(ORG).await;
    assert!(
        to.contains("/settings/connections/sentry?connected="),
        "{to}"
    );
    assert!(r.fake.verified(&uuid), "verified once kept");
    let (_, status) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    let c: Uuid = text(&status["connections"][0]["id"]).parse().unwrap();
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let (_, status) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    assert_eq!(status["resources"], json!(["api", "web"]));

    r.fake
        .put_issue("101", "api", "TypeError in checkout", "unresolved");
    let create = |id: u64, project: &str| {
        r.fake.link_request(
            &uuid,
            id,
            project,
            json!({"team": "ENG", "title": "TypeError in checkout", "description": "Seen 40 times"}),
        )
    };
    // Nothing is reachable until a team takes the project.
    let (s, j) = r
        .send("/webhooks/sentry/issue-link/create", create(101, "api"))
        .await;
    assert_eq!(s, 400, "{j}");
    // A forged signature is refused.
    let (mut headers, body) = create(101, "api");
    headers.retain(|(k, _)| k != "sentry-app-signature");
    headers.push(("sentry-app-signature".into(), "0".repeat(64)));
    assert_eq!(
        r.send("/webhooks/sentry/issue-link/create", (headers, body))
            .await
            .0,
        401
    );

    let path = format!("/integrations/sentry/teams/{}/resources", r.team);
    let (s, j) = r
        .as_owner(Method::PUT, &path, Some(json!({"resources": ["api"]})))
        .await;
    assert_eq!(s, 200, "{j}");
    let (s, made) = r
        .send("/webhooks/sentry/issue-link/create", create(101, "api"))
        .await;
    assert_eq!(s, 200, "{made}");
    assert_eq!(made["project"], "ENG");
    assert_eq!(made["identifier"], "1");
    assert!(
        text(&made["webUrl"]).ends_with("/app/acme/issue/ENG-1"),
        "{made}"
    );
    // Asked again (a replay, a double submit): the same issue.
    let (_, again) = r
        .send("/webhooks/sentry/issue-link/create", create(101, "api"))
        .await;
    assert_eq!(again, made);
    // Another project the team did not take: refused like a missing issue.
    r.fake.put_issue("202", "web", "Slow page", "unresolved");
    let (s, _) = r
        .send("/webhooks/sentry/issue-link/create", create(202, "web"))
        .await;
    assert_eq!(s, 400);

    // The link on the issue points at Sentry's own address, never the request's.
    let (_, issue) = r
        .srv
        .call(
            Method::GET,
            &format!("/api/v1/issues/ENG-1?workspace={}", r.ws),
            Some(&r.owner),
            None,
        )
        .await;
    let id: Uuid = text(&issue["id"]).parse().unwrap();
    let links = r.links(id).await;
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].int("kind"), EXTERNAL_ISSUE);
    assert_eq!(links[0].str("provider"), "sentry");
    assert_eq!(
        links[0].str("url"),
        format!("https://sentry.example.test/organizations/{ORG}/issues/101/")
    );
    assert_eq!(links[0].str("reference"), "API-101");

    // Link an existing issue: an identifier of this workspace only.
    let second = r
        .srv
        .call(
            Method::POST,
            "/api/v1/issues",
            Some(&r.owner),
            Some(json!({"workspace": r.ws, "team": "ENG", "title": "Checkout flaky"})),
        )
        .await
        .1;
    r.fake.put_issue("103", "api", "Timeout", "unresolved");
    let link = |what: &str| {
        r.fake
            .link_request(&uuid, 103, "api", json!({"issue": what}))
    };
    for bad in [
        "ENG-99",
        "OTHER-1",
        "https://elsewhere.test/app/acme/issue/ENG-2",
    ] {
        let (s, _) = r.send("/webhooks/sentry/issue-link/link", link(bad)).await;
        assert_eq!(s, 400, "{bad}");
    }
    let (s, j) = r
        .send("/webhooks/sentry/issue-link/link", link("eng-2"))
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["identifier"], "2");

    // Done in Tracklet resolves in Sentry, for a made issue and a linked one alike.
    r.move_to("ENG-1", "Done").await;
    r.move_to("ENG-2", "Done").await;
    r.tell().await;
    assert_eq!(r.fake.status_of("101").as_deref(), Some("resolved"));
    assert_eq!(r.fake.status_of("103").as_deref(), Some("resolved"));

    // Sentry's echo of what Tracklet just told it moves nothing back.
    let d = r.fake.delivery(&uuid, "issue", "resolved", "101", "echo");
    r.send("/webhooks/connectors/sentry", d).await;
    r.move_to("ENG-1", "Todo").await;
    server::integrations::sync::apply_events(&r.srv.state, c)
        .await
        .unwrap();
    assert_eq!(r.state_of("ENG-1").await, "Todo");
    r.move_to("ENG-1", "Done").await;
    r.tell().await;

    // Sentry reopens both: only the issue made from Sentry follows; a delivery's own word on
    // the status counts for nothing.
    r.fake
        .put_issue("101", "api", "TypeError in checkout", "unresolved");
    r.fake.put_issue("103", "api", "Timeout", "unresolved");
    for (id, said) in [("101", "resolved"), ("103", "unresolved")] {
        let d = r.fake.delivery(&uuid, "issue", "unresolved", id, said);
        let (s, j) = r.send("/webhooks/connectors/sentry", d).await;
        assert_eq!(s, 202, "{j}");
    }
    server::integrations::sync::apply_events(&r.srv.state, c)
        .await
        .unwrap();
    assert_eq!(r.state_of("ENG-1").await, "Todo");
    assert_eq!(r.state_of("ENG-2").await, "Done");
    let _ = second;

    // Resolved in Sentry: the made issue completes, as Sentry's actor, and is not told back.
    r.fake
        .put_issue("101", "api", "TypeError in checkout", "resolved");
    let d = r
        .fake
        .delivery(&uuid, "issue", "resolved", "101", "resolved");
    r.send("/webhooks/connectors/sentry", d).await;
    server::integrations::sync::apply_events(&r.srv.state, c)
        .await
        .unwrap();
    assert_eq!(r.state_of("ENG-1").await, "Done");
    let before = r
        .fake
        .calls()
        .iter()
        .filter(|c| c.starts_with("PUT issue"))
        .count();
    r.tell().await;
    let after = r
        .fake
        .calls()
        .iter()
        .filter(|c| c.starts_with("PUT issue"))
        .count();
    assert_eq!(before, after, "{:?}", r.fake.calls());

    // Tokens are renewed with a signed assertion, no refresh token spent.
    r.fake.expire_tokens();
    r.move_to("ENG-2", "Todo").await;
    r.tell().await;
    assert_eq!(r.fake.status_of("103").as_deref(), Some("unresolved"));
    assert!(
        r.fake.calls().iter().any(|c| c.contains("jwt-bearer")),
        "{:?}",
        r.fake.calls()
    );

    // Uninstalled in Sentry: the connection is released and its tokens erased.
    let d = r.fake.delivery(&uuid, "installation", "deleted", "0", "");
    let (s, _) = r.send("/webhooks/connectors/sentry", d).await;
    assert_eq!(s, 202);
    let held: i64 = sqlx::query_scalar("SELECT count(*) FROM connector_tokens")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(held, 0);
    let (s, _) = r
        .send("/webhooks/sentry/issue-link/create", create(101, "api"))
        .await;
    assert_eq!(s, 404);
}

#[sqlx::test(migrations = "../../migrations")]
async fn installing_again_keeps_one_connection_per_organisation(pool: PgPool) {
    let r = rig(pool.clone()).await;
    let rows = || async {
        let found: Vec<(Uuid, String, bool)> = sqlx::query_as(
            "SELECT id, external_id, revoked_at IS NULL FROM connections
             WHERE provider = 'sentry' AND account = $1",
        )
        .bind(ORG)
        .fetch_all(&pool)
        .await
        .unwrap();
        found
    };
    let (first, to) = r.come_back(ORG).await;
    assert!(to.contains("connected="), "{to}");
    let found = rows().await;
    assert_eq!(found.len(), 1, "{found:?}");
    let id = found[0].0;
    assert_eq!(found[0], (id, first.clone(), true));

    // Uninstalled in Sentry: the connection shows "Access removed".
    let d = r.fake.delivery(&first, "installation", "deleted", "0", "");
    assert_eq!(r.send("/webhooks/connectors/sentry", d).await.0, 202);
    assert!(matches!(rows().await[..], [(_, _, false)]));

    // Installed again, twice: still one connection, the same one, on the newest installation.
    let mut latest = first.clone();
    for _ in 0..2 {
        let (again, to) = r.come_back(ORG).await;
        assert!(to.contains("connected="), "{to}");
        assert_ne!(again, latest);
        assert_eq!(rows().await, vec![(id, again.clone(), true)]);
        latest = again;
    }
    let (_, page) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    let listed = page["connections"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{page}");
    assert_eq!(listed[0]["id"], json!(id));
    // Its kept tokens are the newest installation's, one pair.
    let held: i64 =
        sqlx::query_scalar("SELECT count(*) FROM connector_tokens WHERE connection_id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(held, 1);
    // Deliveries of the old installation no longer reach it.
    let d = r.fake.delivery(&first, "installation", "deleted", "0", "");
    r.send("/webhooks/connectors/sentry", d).await;
    assert_eq!(rows().await, vec![(id, latest, true)]);
}
