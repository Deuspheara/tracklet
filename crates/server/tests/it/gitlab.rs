//! GitLab through the registry, against the stand-in (ADR 0031): connecting keeps the tokens
//! only in the vault, sealed; reconciling adds one signed hook per project; a merge request links
//! to the issue it names and moves it with the same rules as GitHub; forged, unsigned or orphaned
//! deliveries are refused; tokens leave with the person who granted them and with a disconnect.
//! Without an application, a read-only personal access token connects: nothing is written at
//! GitLab, reading finds the changes, and agents link merge requests by name or address.
use crate::support;

use connectors::fake::gitlab::{FakeGitLab, GitLabDelivery, MergeRequest};
use model::*;
use protocol::Op;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::GitLabConfig;
use sqlx::PgPool;
use support::{Srv, server, text};
use sync_server::Store;
use sync_server::testkit::{system_ctx, tx};
use uuid::Uuid;

const VAULT: &str = "1:AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA=";

struct Rig {
    srv: Srv,
    fake: FakeGitLab,
    owner: String,
    me: Uuid,
    ws: Uuid,
    team: Uuid,
    user: u64,
    project: u64,
}

async fn rig(pool: PgPool) -> Rig {
    rig_with(pool, true).await
}

/// With GitLab's OAuth application, or with only its address (read-only tokens).
async fn rig_with(pool: PgPool, oauth: bool) -> Rig {
    rig_on(pool, oauth, None).await
}

/// As `rig_with`, tokens being for the instance at `token_url` when given.
async fn rig_on(pool: PgPool, oauth: bool, token_url: Option<String>) -> Rig {
    let fake = FakeGitLab::start().await.unwrap();
    let url = fake.url.clone();
    let (id, secret) = if oauth {
        (
            connectors::fake::gitlab::CLIENT_ID.into(),
            connectors::fake::gitlab::CLIENT_SECRET.into(),
        )
    } else {
        (String::new(), String::new())
    };
    let (srv, mail) = server(pool, |c| {
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
        c.vault_keys = Some(server::vault::VaultKeys::parse(VAULT).unwrap());
        c.gitlab = Some(GitLabConfig {
            url,
            client_id: id,
            client_secret: secret,
            unsigned_hooks: false,
            token_url,
        });
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&owner), None).await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let user = fake.user("ada");
    let project = fake.project("acme/app", &[user]);
    Rig {
        me: text(&me["id"]).parse().unwrap(),
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        fake,
        owner,
        user,
        project,
    }
}

impl Rig {
    async fn as_owner(&self, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let path = format!("/workspaces/{}{path}", self.ws);
        self.srv.call(method, &path, Some(&self.owner), body).await
    }

    /// Connect GitLab as `user`, signed in as `session`; answers the connection.
    async fn connect(&self, session: &str, user: u64) -> Uuid {
        let path = format!("/workspaces/{}/integrations/gitlab/connect", self.ws);
        let (s, j) = self
            .srv
            .call(Method::POST, &path, Some(session), None)
            .await;
        assert_eq!(s, 200, "{j}");
        let url = text(&j["url"]);
        assert!(url.contains("code_challenge_method=S256"), "{url}");
        let state = url::Url::parse(&url)
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        let code = self.fake.code_for(user, &url);
        let back = format!(
            "{}/api/web/integrations/gitlab/callback?state={state}&code={code}",
            self.srv.base
        );
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let answer = http
            .get(back)
            .header("cookie", format!("tl_session={session}"))
            .send()
            .await
            .unwrap();
        let to = answer.headers()["location"].to_str().unwrap().to_string();
        assert_eq!(answer.status(), 303, "{to}");
        assert!(
            to.contains("/settings/connections/gitlab?connected="),
            "{to}"
        );
        let (_, status) = self
            .as_owner(Method::GET, "/integrations/gitlab", None)
            .await;
        text(&status["connections"][0]["id"]).parse().unwrap()
    }

    async fn deliver(&self, d: &GitLabDelivery) -> (u16, J) {
        let url = d
            .headers
            .iter()
            .find(|(n, _)| n == "x-tracklet-hook-url")
            .map(|(_, v)| v.clone())
            .unwrap();
        let mut request = self.srv.http.post(url);
        for (name, value) in &d.headers {
            request = request.header(name.as_str(), value.as_str());
        }
        let answer = request.body(d.body.clone()).send().await.unwrap();
        (
            answer.status().as_u16(),
            answer.json().await.unwrap_or(J::Null),
        )
    }

    async fn reconcile(&self, connection: Uuid) -> server::integrations::contract::SyncOutcome {
        server::integrations::sync::reconcile(&self.srv.state, connection)
            .await
            .unwrap()
    }

    async fn apply(&self, connection: Uuid) {
        server::integrations::sync::apply_events(&self.srv.state, connection)
            .await
            .unwrap();
    }

    /// A new issue of ENG in Todo: its id and number.
    async fn issue(&self) -> (Uuid, i64) {
        let id = Uuid::now_v7();
        let todo = Uuid::new_v5(&NS, format!("{}/state/1", self.team).as_bytes());
        let f = sync_server::testkit::new_issue_fields(self.team, todo, self.me, "Login", "a0");
        let ops = vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: f,
        }];
        let st = &self.srv.state;
        let r = st
            .engine
            .mutate(&system_ctx(self.ws, Uuid::now_v7()), tx(ops))
            .await
            .unwrap();
        assert!(matches!(r, protocol::ServerMsg::Ack { .. }), "{r:?}");
        let row = st
            .store
            .get(self.ws, ModelKind::Issue, id)
            .await
            .unwrap()
            .unwrap();
        (id, row.int("number"))
    }

    /// Which default status (0 backlog … 4 canceled) the issue is in.
    async fn at(&self, issue: Uuid) -> usize {
        let st = &self.srv.state;
        let row = st
            .store
            .get(self.ws, ModelKind::Issue, issue)
            .await
            .unwrap()
            .unwrap();
        (0..5)
            .find(|n| {
                row.id_field("state_id")
                    == Some(Uuid::new_v5(
                        &NS,
                        format!("{}/state/{n}", self.team).as_bytes(),
                    ))
            })
            .unwrap()
    }

    async fn rows(&self, model: ModelKind, issue: Uuid) -> Vec<Row> {
        self.srv
            .state
            .store
            .by_index(self.ws, model, "issue_id", issue)
            .await
            .unwrap()
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.srv.state.pg)
            .await
            .unwrap()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_merge_request_links_the_issue_it_names_and_moves_it(pool: PgPool) {
    let rig = rig(pool).await;
    let connection = rig.connect(&rig.owner.clone(), rig.user).await;
    // The code-review rules are GitHub's, for a GitLab-only workspace too.
    let path = format!("/github/teams/{}", rig.team);
    let (s, j) = rig
        .as_owner(Method::PUT, &path, Some(json!({"enabled": true})))
        .await;
    assert_eq!(s, 200, "{j}");

    // The tokens are only in the vault, sealed; no answer carries them.
    let sealed: Vec<u8> = sqlx::query_scalar("SELECT sealed FROM connector_tokens")
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&sealed).contains("at-"));
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    assert_eq!(status["connections"][0]["tokens"], true);
    assert_eq!(status["connector"]["sign_in"], "oauth");
    assert!(!status.to_string().contains("at-"), "{status}");
    assert!(!status.to_string().contains("rt-"), "{status}");

    // Reconciling lists the project and adds its hook, once.
    rig.reconcile(connection).await;
    rig.reconcile(connection).await;
    assert_eq!(rig.fake.hooks(rig.project).len(), 1);
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    assert_eq!(
        status["connections"][0]["repositories"],
        json!(["acme/app"])
    );

    let (issue, n) = rig.issue().await;
    let mut mr = MergeRequest::open(5, &format!("ENG-{n} fix the login"), "fix-login");
    mr.description = format!("Closes ENG-{n}");
    rig.fake.put_mr(rig.project, mr.clone());
    let deliveries = rig.fake.mr_deliveries(rig.project, 5, "open");
    assert_eq!(deliveries.len(), 1);
    let (s, j) = rig.deliver(&deliveries[0]).await;
    assert_eq!(s, 202, "{j}");
    // Again: the same delivery is kept once.
    let (_, j) = rig.deliver(&deliveries[0]).await;
    assert_eq!(j["duplicate"], true);
    rig.apply(connection).await;
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    let dead: Vec<(String, String)> = sqlx::query_as("SELECT what, problem FROM sync_dead_letters")
        .fetch_all(&rig.srv.state.pg)
        .await
        .unwrap();
    let events: Vec<(String, bool)> =
        sqlx::query_as("SELECT kind, applied_at IS NOT NULL FROM connector_events")
            .fetch_all(&rig.srv.state.pg)
            .await
            .unwrap();
    assert_eq!(links.len(), 1, "{links:?} {dead:?} n={n} {events:?}");
    assert_eq!(links[0].str("provider"), "gitlab");
    assert_eq!(
        links[0].str("url"),
        format!(
            "https://{}/acme/app/-/merge_requests/5",
            rig.fake.url.trim_start_matches("http://")
        )
    );
    assert!(rig.rows(ModelKind::GitLink, issue).await.is_empty());
    let started = rig.at(issue).await;
    assert!(started >= 2, "moved on: {started}");
    let history = rig.rows(ModelKind::IssueHistory, issue).await;
    let gitlab = connector_actor_id(rig.ws, "gitlab");
    assert!(history.iter().any(
        |h| h.str("field") == EXTERNAL_HISTORY_FIELD && h.id_field("actor_id") == Some(gitlab)
    ));

    // Merged: done, as GitHub's rules say.
    mr.state = "merged";
    mr.updated += 5;
    rig.fake.put_mr(rig.project, mr);
    for d in rig.fake.mr_deliveries(rig.project, 5, "merge") {
        assert_eq!(rig.deliver(&d).await.0, 202);
    }
    rig.apply(connection).await;
    assert_eq!(rig.at(issue).await, 3);
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    assert_eq!(links[0].int("state"), GIT_MERGED);

    // The phones' and web's issue page lists it with GitHub's.
    let detail: J = rig
        .srv
        .http
        .get(format!(
            "{}/api/web/workspaces/{}/issues/{issue}",
            rig.srv.base, rig.ws
        ))
        .header("cookie", format!("tl_session={}", rig.owner))
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(detail["code_links"][0]["provider"], "gitlab", "{detail}");
    assert_eq!(detail["code_links"][0]["state"], GIT_MERGED);

    // Forged, unsigned, and for a connection nobody has.
    let mut forged = rig.fake.mr_deliveries(rig.project, 5, "update").remove(0);
    for (name, value) in forged.headers.iter_mut() {
        if name == "x-gitlab-token" {
            value.replace_range(value.len() - 4.., "0000");
        }
    }
    assert_eq!(rig.deliver(&forged).await.0, 401);
    let mut unsigned = rig.fake.mr_deliveries(rig.project, 5, "update").remove(0);
    unsigned.headers.retain(|(n, _)| n != "webhook-signature");
    assert_eq!(rig.deliver(&unsigned).await.0, 401);

    // Disconnecting removes the hooks and revokes the tokens; the old hook's deliveries are gone.
    let leftover = rig.fake.mr_deliveries(rig.project, 5, "update").remove(0);
    let tail = format!("/integrations/gitlab/{connection}");
    let (s, j) = rig.as_owner(Method::DELETE, &tail, None).await;
    assert_eq!(s, 200, "{j}");
    assert!(rig.fake.hooks(rig.project).is_empty());
    assert!(!rig.fake.granted(rig.user));
    assert_eq!(rig.count("SELECT count(*) FROM connector_tokens").await, 0);
    assert_eq!(rig.deliver(&leftover).await.0, 410);
    // The links stay on the issue.
    assert_eq!(rig.rows(ModelKind::ExternalLink, issue).await.len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn tokens_leave_with_the_person_who_granted_them(pool: PgPool) {
    let rig = rig(pool).await;
    // The owner connects, then leaves the workspace (a member removed).
    let connection = rig.connect(&rig.owner.clone(), rig.user).await;
    rig.reconcile(connection).await;
    assert!(rig.fake.granted(rig.user));
    let pg = &rig.srv.state.pg;
    sqlx::query("DELETE FROM workspace_members WHERE account_id = $1")
        .bind(rig.me)
        .execute(pg)
        .await
        .unwrap();
    let outcome = rig.reconcile(connection).await;
    assert!(
        matches!(
            outcome,
            server::integrations::contract::SyncOutcome::Revoked
        ),
        "{outcome:?}"
    );
    assert!(!rig.fake.granted(rig.user), "given back at GitLab");
    assert_eq!(rig.count("SELECT count(*) FROM connector_tokens").await, 0);
    sqlx::query("INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1, $2)")
        .bind(rig.ws)
        .bind(rig.me)
        .execute(pg)
        .await
        .unwrap();
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    assert_eq!(status["connections"][0]["revoked"], true);
    assert!(text(&status["connections"][0]["problem"]).contains("left"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_withdrawn_grant_revokes_the_connection(pool: PgPool) {
    let rig = rig(pool).await;
    let connection = rig.connect(&rig.owner.clone(), rig.user).await;
    rig.reconcile(connection).await;
    // Refused early: refreshed once, and it goes on.
    rig.fake.expire_tokens();
    let outcome = rig.reconcile(connection).await;
    assert!(
        matches!(
            outcome,
            server::integrations::contract::SyncOutcome::Done { .. }
        ),
        "{outcome:?}"
    );
    rig.fake.revoke_grants(rig.user);
    rig.fake.expire_tokens();
    let outcome = rig.reconcile(connection).await;
    assert!(
        matches!(
            outcome,
            server::integrations::contract::SyncOutcome::Revoked
        ),
        "{outcome:?}"
    );
    assert_eq!(rig.count("SELECT count(*) FROM connector_tokens").await, 0);
    // Connecting again starts afresh, under a new id: hooks of the old one never verify again.
    let again = rig.connect(&rig.owner.clone(), rig.user).await;
    assert_ne!(again, connection);
    assert_eq!(rig.count("SELECT count(*) FROM connector_tokens").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_read_only_token_connects_and_reconciling_links_merge_requests(pool: PgPool) {
    let rig = rig_with(pool, false).await;
    // No GitLab application here: signing in is not offered, a token is.
    let (s, j) = rig
        .as_owner(Method::POST, "/integrations/gitlab/connect", None)
        .await;
    assert_eq!(s, 409, "{j}");
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    assert_eq!(status["configured"], true, "{status}");
    assert_eq!(
        (&status["sign_in"], &status["token"]),
        (&json!(false), &json!(true)),
        "{status}"
    );

    // Only an admin signed in as themselves, and only a read-only token.
    let writer = rig
        .fake
        .personal_token(rig.user, &["api"], Some("2099-01-01"));
    let (s, j) = rig
        .as_owner(
            Method::POST,
            "/integrations/gitlab/token",
            Some(json!({ "token": writer })),
        )
        .await;
    assert_eq!(s, 400, "{j}");
    assert!(text(&j["error"]).contains("more than read"), "{j}");
    let token = rig
        .fake
        .personal_token(rig.user, &["read_api"], Some("2099-03-04"));
    let path = format!("/workspaces/{}/integrations/gitlab/token", rig.ws);
    let (_, agent_token) = server::operator::agent_token(&rig.srv.state, "acme", "Bot")
        .await
        .unwrap();
    let (s, _) = rig
        .srv
        .call(
            Method::POST,
            &path,
            Some(&agent_token),
            Some(json!({ "token": token })),
        )
        .await;
    assert_eq!(s, 403, "an agent's token may not connect");
    let (s, j) = rig
        .as_owner(
            Method::POST,
            "/integrations/gitlab/token",
            Some(json!({ "token": token })),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["account"], "ada");
    assert!(!j.to_string().contains(&token));
    let connection: Uuid = text(&j["connection"]).parse().unwrap();

    // Kept only in the vault, sealed, and never answered.
    let sealed: Vec<u8> = sqlx::query_scalar("SELECT sealed FROM connector_tokens")
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&sealed).contains(&token));
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    assert_eq!(status["connections"][0]["tokens"], true);
    assert!(!status.to_string().contains(&token), "{status}");

    // A merge request naming an issue links it on the next reconciliation, with no hook.
    let path = format!("/github/teams/{}", rig.team);
    let (s, j) = rig
        .as_owner(Method::PUT, &path, Some(json!({"enabled": true})))
        .await;
    assert_eq!(s, 200, "{j}");
    let (issue, n) = rig.issue().await;
    let mut mr = MergeRequest::open(12, &format!("ENG-{n} read the corp firmware"), "eng-fw");
    rig.fake.put_mr(rig.project, mr.clone());
    let outcome = rig.reconcile(connection).await;
    rig.apply(connection).await;
    assert!(rig.fake.hooks(rig.project).is_empty(), "no webhook added");
    // Nothing announces its changes, so it is read every quarter of an hour or so.
    let server::integrations::contract::SyncOutcome::Done { next_in_ms, .. } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(next_in_ms <= 17 * 60_000, "{next_in_ms}");
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    let dead: Vec<(String, String)> = sqlx::query_as("SELECT what, problem FROM sync_dead_letters")
        .fetch_all(&rig.srv.state.pg)
        .await
        .unwrap();
    assert_eq!(
        links.len(),
        1,
        "{outcome:?} {dead:?} {:?}",
        rig.fake.calls()
    );
    assert_eq!(links[0].str("provider"), "gitlab");
    assert_ne!(links[0].int("state"), GIT_MERGED);

    // Merged at GitLab: the next reconciliation moves the link and the issue.
    mr.state = "merged";
    mr.updated += 5;
    rig.fake.put_mr(rig.project, mr);
    rig.reconcile(connection).await;
    rig.apply(connection).await;
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    assert_eq!(links[0].int("state"), GIT_MERGED);
    assert_eq!(rig.at(issue).await, 3, "done, as GitHub's rules say");
    // Found by reading, not lost by a webhook: the connection is not shown as failing.
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    assert_ne!(status["connections"][0]["health"], "failing", "{status}");

    // Revoked at GitLab: the connection ends at the next reconciliation.
    rig.fake.revoke_personal(&token);
    let outcome = rig.reconcile(connection).await;
    assert!(
        matches!(
            outcome,
            server::integrations::contract::SyncOutcome::Revoked
        ),
        "{outcome:?}"
    );

    // Disconnecting forgets the token; nothing was ever written at GitLab.
    let tail = format!("/integrations/gitlab/{connection}");
    let (s, j) = rig.as_owner(Method::DELETE, &tail, None).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(rig.count("SELECT count(*) FROM connector_tokens").await, 0);
    assert_eq!(rig.fake.writes(), Vec::<String>::new());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_operator_connects_a_token_read_from_standard_input(pool: PgPool) {
    let rig = rig_with(pool, false).await;
    let token = rig.fake.personal_token(rig.user, &["read_api"], None);
    let (connection, account) =
        server::operator::connect_token(&rig.srv.state, "acme", "gitlab", &token)
            .await
            .unwrap();
    assert_eq!(account, "ada");
    let made_by: Uuid = sqlx::query_scalar("SELECT created_by FROM connections WHERE id = $1")
        .bind(connection)
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    assert_eq!(made_by, rig.me);
    let wrong = server::operator::connect_token(&rig.srv.state, "acme", "gitlab", "glpat-nope")
        .await
        .unwrap_err();
    assert!(wrong.to_string().contains("did not accept"), "{wrong}");
    assert_eq!(rig.fake.writes(), Vec::<String>::new());
}

impl Rig {
    /// A personal API key of the owner, as an agent holds it.
    async fn key(&self) -> String {
        let path = format!("/workspaces/{}/tokens", self.ws);
        let body = json!({"name": "agent", "scopes": "read,write,comment"});
        let (s, j) = self
            .srv
            .call(Method::POST, &path, Some(&self.owner), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
        text(&j["token"])
    }

    async fn tool(&self, key: &str, tool: &str, input: J) -> J {
        let body = json!({"workspace": self.ws, "input": input});
        let path = format!("/api/v1/ai/tools/{tool}");
        let (s, j) = self
            .srv
            .call(Method::POST, &path, Some(key), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
        j
    }

    /// Connected with a read-only token, the team's code rules on.
    async fn token_connected(&self) -> Uuid {
        let token = self
            .fake
            .personal_token(self.user, &["read_api"], Some("2099-03-04"));
        let (s, j) = self
            .as_owner(
                Method::POST,
                "/integrations/gitlab/token",
                Some(json!({ "token": token })),
            )
            .await;
        assert_eq!(s, 200, "{j}");
        let path = format!("/github/teams/{}", self.team);
        let (s, j) = self
            .as_owner(Method::PUT, &path, Some(json!({"enabled": true})))
            .await;
        assert_eq!(s, 200, "{j}");
        let (_, status) = self
            .as_owner(Method::GET, "/integrations/gitlab", None)
            .await;
        text(&status["connections"][0]["id"]).parse().unwrap()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agent_links_a_merge_request_by_name_or_address(pool: PgPool) {
    let rig = rig_with(pool, false).await;
    let connection = rig.token_connected().await;
    let key = rig.key().await;
    let (issue, n) = rig.issue().await;
    let mut mr = MergeRequest::open(57, "Refactor the lamp driver", "lamp");
    rig.fake.put_mr(rig.project, mr.clone());
    rig.fake.put_mr(
        rig.project,
        MergeRequest::open(58, "Another change", "other"),
    );
    let link = |pull: &str| json!({"issue": format!("ENG-{n}"), "pull_request": pull});

    let read = rig
        .tool(
            &key,
            "get_pull_request",
            json!({"pull_request": "acme/app!57"}),
        )
        .await;
    assert_eq!(
        read["result"]["title"], "Refactor the lamp driver",
        "{read}"
    );
    assert_eq!(read["result"]["pull_request"], "acme/app!57");

    let done = rig
        .tool(&key, "link_pr_to_issue", link("acme/app!57"))
        .await;
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!(done["result"]["pull_request"], "acme/app!57", "{done}");
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    assert_eq!(links.len(), 1, "{links:?}");
    assert_eq!(links[0].str("provider"), "gitlab");
    assert_eq!(links[0].int("kind"), GIT_PULL_REQUEST);
    assert_eq!(links[0].int("state"), GIT_OPEN);
    assert!(rig.rows(ModelKind::GitLink, issue).await.is_empty());
    let host = rig.fake.url.trim_start_matches("http://").to_string();
    assert_eq!(
        links[0].str("url"),
        format!("https://{host}/acme/app/-/merge_requests/57")
    );
    let history = rig.rows(ModelKind::IssueHistory, issue).await;
    assert!(
        history
            .iter()
            .any(|h| h.str("to_value") == "merge request acme/app!57 (through an agent)"),
        "{history:?}"
    );
    // By its address, again: nothing more to write.
    let by_url = format!("{}/acme/app/-/merge_requests/57", rig.fake.url);
    let again = rig.tool(&key, "link_pr_to_issue", link(&by_url)).await;
    assert_eq!(again["status"], "done", "{again}");
    assert_eq!(rig.rows(ModelKind::ExternalLink, issue).await.len(), 1);

    // The issue says so over the API, as MCP's get_issue reads it.
    let path = format!("/api/v1/issues/ENG-{n}?workspace={}", rig.ws);
    let (s, got) = rig.srv.call(Method::GET, &path, Some(&key), None).await;
    assert_eq!(s, 200, "{got}");
    let code = &got["code_links"][0];
    assert_eq!(code["forge"], "gitlab", "{got}");
    assert_eq!(code["kind"], "pull_request");
    assert_eq!(code["repository"], "acme/app");
    assert_eq!(code["number"], 57);
    assert_eq!(code["state"], "open");
    let gated = rig
        .tool(&key, "get_issue", json!({"issue": format!("ENG-{n}")}))
        .await;
    assert_eq!(gated["result"]["links"][0]["forge"], "gitlab", "{gated}");

    // Merged at GitLab: the next reading moves the pinned link, though its title names no issue.
    mr.state = "merged";
    mr.updated += 5;
    rig.fake.put_mr(rig.project, mr);
    rig.reconcile(connection).await;
    rig.apply(connection).await;
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    assert_eq!(links.len(), 1, "{links:?}");
    assert_eq!(links[0].int("state"), GIT_MERGED);
    let (_, got) = rig.srv.call(Method::GET, &path, Some(&key), None).await;
    assert_eq!(got["code_links"][0]["state"], "merged", "{got}");

    // Undone: the link goes.
    let second = rig
        .tool(&key, "link_pr_to_issue", link("acme/app!58"))
        .await;
    assert_eq!(second["status"], "done", "{second}");
    assert_eq!(rig.rows(ModelKind::ExternalLink, issue).await.len(), 2);
    let undo = format!(
        "/workspaces/{}/ai/calls/{}/undo",
        rig.ws,
        text(&second["call"])
    );
    let (s, j) = rig
        .srv
        .call(Method::POST, &undo, Some(&rig.owner), None)
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(rig.rows(ModelKind::ExternalLink, issue).await.len(), 1);

    // Refused, saying why: a comment, an unknown merge request, a project not reached, an issue
    // of GitLab, another GitLab.
    let said = |j: &J| j["problem"].as_str().unwrap_or_default().to_string();
    let mut commented = link("acme/app!57");
    commented["comment"] = json!("Linked from Tracklet");
    let refused = rig.tool(&key, "link_pr_to_issue", commented).await;
    assert!(
        said(&refused).contains("GitHub pull requests only"),
        "{refused}"
    );
    for (pull, why) in [
        ("acme/app!99", "there is no merge request acme/app!99"),
        ("other/secret!1", "no GitLab connection"),
        (
            &format!("{}/acme/app/-/issues/7", rig.fake.url),
            "GitLab issues are not linked",
        ),
        (
            "https://gitlab.com/acme/app/-/merge_requests/57",
            "this server's GitLab is",
        ),
    ] {
        let refused = rig.tool(&key, "link_pr_to_issue", link(pull)).await;
        assert!(said(&refused).contains(why), "{pull}: {refused}");
    }
    assert_eq!(
        rig.fake.writes(),
        Vec::<String>::new(),
        "nothing written at GitLab"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn tokens_read_their_own_instance_while_oauth_stays_on_gitlab_com(pool: PgPool) {
    // OAuth on one instance (gitlab.com in production), tokens for another (the corporate one).
    let corp = FakeGitLab::start().await.unwrap();
    let rig = rig_on(pool, true, Some(corp.url.clone())).await;
    let oauth = rig.connect(&rig.owner.clone(), rig.user).await;
    let ada = corp.user("ada.corp");
    let firmware = corp.project("hw/firmware", &[]);
    corp.reporter(firmware, ada);
    let token = corp.personal_token(ada, &["read_api"], None);
    // The token is checked with the corporate instance, not gitlab.com.
    let (s, j) = rig
        .as_owner(
            Method::POST,
            "/integrations/gitlab/token",
            Some(json!({ "token": token })),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["account"], "ada.corp");
    let reading: Uuid = text(&j["connection"]).parse().unwrap();
    assert_ne!(reading, oauth);
    let path = format!("/github/teams/{}", rig.team);
    let (s, j) = rig
        .as_owner(Method::PUT, &path, Some(json!({"enabled": true})))
        .await;
    assert_eq!(s, 200, "{j}");

    // Each connection reads its own instance; hooks only on the OAuth one.
    rig.reconcile(oauth).await;
    rig.reconcile(reading).await;
    assert_eq!(rig.fake.hooks(rig.project).len(), 1);
    assert!(corp.hooks(firmware).is_empty());
    let (_, status) = rig
        .as_owner(Method::GET, "/integrations/gitlab", None)
        .await;
    let reached: Vec<J> = status["connections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["repositories"].clone())
        .collect();
    assert!(reached.contains(&json!(["hw/firmware"])), "{status}");
    assert!(reached.contains(&json!(["acme/app"])), "{status}");

    // An agent links a corporate merge request by its address; the link points there.
    let (issue, n) = rig.issue().await;
    corp.put_mr(firmware, MergeRequest::open(7, "Lamp driver", "lamp"));
    let key = rig.key().await;
    let by_url = format!("{}/hw/firmware/-/merge_requests/7", corp.url);
    let input = json!({"issue": format!("ENG-{n}"), "pull_request": by_url});
    let done = rig.tool(&key, "link_pr_to_issue", input).await;
    assert_eq!(done["status"], "done", "{done}");
    let links = rig.rows(ModelKind::ExternalLink, issue).await;
    let corp_host = corp.url.trim_start_matches("http://").to_string();
    assert_eq!(
        links[0].str("url"),
        format!("https://{corp_host}/hw/firmware/-/merge_requests/7")
    );
    // By name too: the connection that reaches the project answers.
    let input = json!({"issue": format!("ENG-{n}"), "pull_request": "hw/firmware!7"});
    let again = rig.tool(&key, "link_pr_to_issue", input).await;
    assert_eq!(again["status"], "done", "{again}");
    assert_eq!(rig.rows(ModelKind::ExternalLink, issue).await.len(), 1);
    // The corporate instance's project is not looked for on gitlab.com by address.
    let elsewhere = format!("{}/hw/firmware/-/merge_requests/7", rig.fake.url);
    let input = json!({"issue": format!("ENG-{n}"), "pull_request": elsewhere});
    let refused = rig.tool(&key, "link_pr_to_issue", input).await;
    assert!(
        refused["problem"]
            .as_str()
            .unwrap_or_default()
            .contains("no GitLab connection"),
        "{refused}"
    );
    assert_eq!(
        corp.writes(),
        Vec::<String>::new(),
        "nothing written at the corporate GitLab"
    );
}
