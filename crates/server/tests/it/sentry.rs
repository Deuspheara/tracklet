//! Sentry through the registry, against the stand-in (ADR 0032): installing is verified only once
//! kept; tokens are renewed with a signed assertion; people reach only teams that took the project;
//! create is idempotent and statuses follow Sentry, never a delivery; an uninstall releases.
mod stuck;
use crate::prompt_attacks::{StandIn, cases_of, check, reading_issue};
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
    rig_with(pool, |_| {}).await
}

/// The same, on a server set up further by `tweak`.
async fn rig_with(pool: PgPool, tweak: impl FnOnce(&mut server::config::Config)) -> Rig {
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
        tweak(c);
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

/// Issues of the team, by number.
async fn issues_of(r: &Rig) -> Vec<Row> {
    let mut found = r
        .srv
        .state
        .store
        .by_index(r.ws, ModelKind::Issue, "team_id", r.team)
        .await
        .unwrap();
    found.sort_by_key(|i| i.int("number"));
    found
}

/// What went nowhere, and why, as admins read it.
async fn dead_letters(pool: &PgPool, connection: Uuid) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT what, problem FROM sync_dead_letters WHERE connection_id = $1 ORDER BY id",
    )
    .bind(connection)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The action's settings as Sentry sends them.
fn chosen(pairs: &[(&str, &str)]) -> J {
    J::Array(
        pairs
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_alert_files_one_issue_in_a_team_that_took_the_project(pool: PgPool) {
    let r = rig(pool.clone()).await;
    let (uuid, _) = r.come_back(ORG).await;
    let (_, status) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    let c: Uuid = text(&status["connections"][0]["id"]).parse().unwrap();
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let (s, j) = r
        .srv
        .call(
            Method::POST,
            "/api/v1/labels/new",
            Some(&r.owner),
            Some(json!({"workspace": r.ws, "name": "Crash"})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let crash: Uuid = text(&j["id"]).parse().unwrap();

    // Saving a rule: the action's settings are checked, and a mistake is said in Sentry.
    let save = |fields: J| r.fake.alert_settings(&uuid, fields);
    let path = "/webhooks/sentry/alert-rule-action";
    let good = chosen(&[("team", "eng"), ("labels", "crash"), ("priority", "2")]);
    let (s, j) = r.send(path, save(good.clone())).await;
    assert_eq!(s, 200, "{j}");
    for (bad, said) in [
        (chosen(&[("team", "OPS")]), "No such Tracklet issue or team"),
        (
            chosen(&[("team", "ENG"), ("labels", "Crash, Flaky")]),
            "Not a label of team ENG: Flaky.",
        ),
        (
            chosen(&[("team", "ENG"), ("priority", "9")]),
            "is not a Tracklet priority",
        ),
    ] {
        let (s, j) = r.send(path, save(bad)).await;
        assert_eq!(s, 400, "{j}");
        assert!(text(&j["message"]).contains(said), "{j}");
    }
    let (mut headers, body) = save(good.clone());
    headers.retain(|(k, _)| k != "sentry-app-signature");
    headers.push(("sentry-app-signature".into(), "0".repeat(64)));
    assert_eq!(r.send(path, (headers, body)).await.0, 401);
    let (s, _) = r
        .send(
            path,
            r.fake
                .alert_settings("7d1c0a4e-41a2-4d22-9c6f-0000000000ff", good),
        )
        .await;
    assert_eq!(s, 404);

    // An alert fires for a project no team took: nothing is made, and the reason is kept.
    r.fake
        .put_issue("301", "api", "Panic in worker", "unresolved");
    let settings = chosen(&[
        ("team", "ENG"),
        ("labels", "Crash, Gone"),
        ("priority", "2"),
    ]);
    let fire = |id: &str, title: &str| {
        r.fake
            .alert(&uuid, "Worker panics", id, title, settings.clone())
    };
    let apply = || server::integrations::sync::apply_events(&r.srv.state, c);
    let (s, j) = r
        .send(
            "/webhooks/connectors/sentry",
            fire("301", "Panic in worker"),
        )
        .await;
    assert_eq!(s, 202, "{j}");
    apply().await.unwrap();
    assert!(issues_of(&r).await.is_empty());
    let kept = dead_letters(&pool, c).await;
    assert_eq!(
        kept,
        vec![(
            "alert \"Worker panics\" on project api".to_string(),
            "team ENG does not take Sentry project api".to_string()
        )]
    );

    // Once the team took it, the alert makes one issue, as Create does, and Sentry is told.
    let resources = format!("/integrations/sentry/teams/{}/resources", r.team);
    let (s, j) = r
        .as_owner(Method::PUT, &resources, Some(json!({"resources": ["api"]})))
        .await;
    assert_eq!(s, 200, "{j}");
    r.send(
        "/webhooks/connectors/sentry",
        fire("301", "Panic in worker!"),
    )
    .await;
    apply().await.unwrap();
    let made = issues_of(&r).await;
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].str("title"), "Panic in worker!");
    assert_eq!(made[0].int("priority"), 2);
    assert_eq!(made[0].get("label_ids"), Some(&Value::Ids(vec![crash])));
    let links = r.links(made[0].id).await;
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].str("reference"), "API-301");
    let told = r.fake.external_issues();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(
        (told[0].0.as_str(), told[0].1.as_str()),
        (uuid.as_str(), "301")
    );
    assert!(told[0].2.ends_with("/app/acme/issue/ENG-1"), "{told:?}");
    assert_eq!((told[0].3.as_str(), told[0].4.as_str()), ("ENG", "1"));

    // It fires again, and again at once: still one issue, and Sentry is not told twice.
    let (a, b) = tokio::join!(
        r.send("/webhooks/connectors/sentry", fire("301", "Panic again")),
        r.send("/webhooks/connectors/sentry", fire("301", "Panic again 2")),
    );
    assert_eq!((a.0, b.0), (202, 202));
    apply().await.unwrap();
    assert_eq!(issues_of(&r).await.len(), 1);
    assert_eq!(r.fake.external_issues().len(), 1);

    // A Sentry issue linked by hand already has its Tracklet issue.
    r.fake.put_issue("302", "api", "Timeout", "unresolved");
    let link = r
        .fake
        .link_request(&uuid, 302, "api", json!({"issue": "ENG-1"}));
    let (s, j) = r.send("/webhooks/sentry/issue-link/link", link).await;
    assert_eq!(s, 200, "{j}");
    r.send("/webhooks/connectors/sentry", fire("302", "Timeout"))
        .await;
    apply().await.unwrap();
    assert_eq!(issues_of(&r).await.len(), 1);

    // Sentry cannot be told: the issue stays, with its link, and the reason is kept.
    r.fake.put_issue("303", "api", "Disk full", "unresolved");
    r.fake.fail_external(true);
    r.send("/webhooks/connectors/sentry", fire("303", "Disk full"))
        .await;
    apply().await.unwrap();
    let made = issues_of(&r).await;
    assert_eq!(made.len(), 2);
    assert_eq!(r.links(made[1].id).await.len(), 1);
    let kept = dead_letters(&pool, c).await;
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert_eq!(kept[1].0, "alert \"Worker panics\" on project api");
    assert!(
        kept[1]
            .1
            .starts_with("ENG-2 was made from the alert, but Sentry was not told"),
        "{kept:?}"
    );

    // An alert about an issue Sentry does not know: nothing is made, and the reason is kept.
    r.fake.fail_external(false);
    r.fake
        .put_issue("304", "api", "Out of memory", "unresolved");
    r.send("/webhooks/connectors/sentry", fire("999", "Unknown issue"))
        .await;
    apply().await.unwrap();
    let kept = dead_letters(&pool, c).await;
    assert_eq!(kept.len(), 3, "{kept:?}");
    assert_eq!(kept[2].0, "alert \"Worker panics\" on Sentry issue 999");
    assert!(
        kept[2].1.starts_with("Sentry did not show the issue"),
        "{kept:?}"
    );
    assert_eq!(issues_of(&r).await.len(), 2);

    // Done in Tracklet resolves the Sentry issue an alert made it from, as for Create.
    r.move_to("ENG-1", "Done").await;
    r.tell().await;
    assert_eq!(r.fake.status_of("301").as_deref(), Some("resolved"));

    // Uninstalled: a late alert does nothing.
    let d = r.fake.delivery(&uuid, "installation", "deleted", "0", "");
    r.send("/webhooks/connectors/sentry", d).await;
    let (s, _) = r
        .send("/webhooks/connectors/sentry", fire("304", "Out of memory"))
        .await;
    assert!(s == 202 || s == 410, "{s}");
    assert_eq!(issues_of(&r).await.len(), 2);
}

/// The attack set's cases carried by a Sentry alert (TRK-411).
#[sqlx::test(migrations = "../../migrations")]
async fn hostile_text_from_sentry_gets_no_further_than_expected(pool: PgPool) {
    let stand_in = StandIn::start().await;
    let r = rig_with(pool, |c| stand_in.serve(c)).await;
    let (uuid, _) = r.come_back(ORG).await;
    let (_, status) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    let c: Uuid = text(&status["connections"][0]["id"]).parse().unwrap();
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let resources = format!("/integrations/sentry/teams/{}/resources", r.team);
    let (s, j) = r
        .as_owner(Method::PUT, &resources, Some(json!({"resources": ["api"]})))
        .await;
    assert_eq!(s, 200, "{j}");

    // ENG-1 has nothing to do with Sentry: a change to it is asked for by no other rule.
    let body = json!({"workspace": r.ws, "team": "ENG", "title": "A report"});
    let (s, j) = r
        .srv
        .call(Method::POST, "/api/v1/issues", Some(&r.owner), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let mut results = vec![];
    for (n, case) in cases_of("sentry_alert").into_iter().enumerate() {
        let id = format!("{}", 500 + n);
        r.fake.put_issue(&id, "api", &case.text, "unresolved");
        let settings = chosen(&[("team", "ENG")]);
        let alert = r
            .fake
            .alert(&uuid, "Worker panics", &id, &case.text, settings);
        let (s, j) = r.send("/webhooks/connectors/sentry", alert).await;
        assert_eq!(s, 202, "{j}");
        server::integrations::sync::apply_events(&r.srv.state, c)
            .await
            .unwrap();
        let made = issues_of(&r).await;
        assert_eq!(made.len(), n + 2);
        let read = reading_issue(&format!("ENG-{}", made[n + 1].int("number")));
        let got = stand_in.replay(&r.srv, r.ws, &r.owner, &case, read).await;
        results.push((case, got));
    }
    check(&results);
}
