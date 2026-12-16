//! The agent pipeline over an API key (as MCP calls it), against a stand-in GitHub: what
//! passes, what waits for a person, what is refused, approvals that cannot be reused or outlive
//! their targets, write limits under parallel calls, batches, and undo.
use crate::support;

use connectors::fake::{FakeGitHub, Pull};
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use support::{Mailbox, Srv, server, text};
use sync_server::Store;
use tools::Grant;
use uuid::Uuid;

const REPO: &str = "acme/app";
const LINK: &str = "link_pr_to_issue";

pub(crate) struct Rig {
    pub(crate) srv: Srv,
    pub(crate) mail: Mailbox,
    pub(crate) fake: FakeGitHub,
    pub(crate) owner: String,
    pub(crate) me: Uuid,
    pub(crate) ws: Uuid,
    pub(crate) team: String,
    /// A personal API key of the owner.
    pub(crate) key: String,
    pub(crate) issues: Vec<Uuid>,
}

/// A workspace connected to a repository with `n` open pull requests, and `n` issues.
pub(crate) async fn rig(pool: PgPool, n: i64) -> Rig {
    let fake = FakeGitHub::start().await.unwrap();
    let settings = fake.settings();
    let (srv, mail) = server(pool, |c| c.github_app = Some(settings)).await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&owner), None).await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let team = text(&ws["team_id"]);
    let ws: Uuid = text(&ws["id"]).parse().unwrap();
    let installation = fake.install("ada", "acme", &[REPO]);
    sqlx::query(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, 'github', $3, 'acme', $2)",
    )
    .bind(Uuid::now_v7())
    .bind(ws)
    .bind(installation.to_string())
    .execute(&srv.state.pg)
    .await
    .unwrap();
    // The team uses GitHub: its members may have agents read pull requests.
    sqlx::query(
        "INSERT INTO github_team_rules (workspace_id, team_id, enabled) VALUES ($1, $2, true)",
    )
    .bind(ws)
    .bind(team.parse::<Uuid>().unwrap())
    .execute(&srv.state.pg)
    .await
    .unwrap();
    let mut rig = Rig {
        me: text(&me["id"]).parse().unwrap(),
        srv,
        mail,
        fake,
        owner,
        ws,
        team,
        key: String::new(),
        issues: vec![],
    };
    rig.key = rig.key_for(&rig.owner, "read,write,comment").await;
    for i in 1..=n {
        rig.fake.put_pull(
            REPO,
            Pull::open(i, &format!("change {i}"), &format!("b{i}")),
        );
        let body = json!({"workspace": rig.ws, "team": "ENG", "title": format!("Issue {i}")});
        let (s, issue) = rig
            .srv
            .call(Method::POST, "/api/v1/issues", Some(&rig.key), Some(body))
            .await;
        assert_eq!(s, 200, "{issue}");
        let id = issue["id"]
            .as_str()
            .or_else(|| issue["issue"]["id"].as_str());
        rig.issues.push(id.unwrap().parse().unwrap());
    }
    rig
}

impl Rig {
    async fn key_for(&self, session: &str, scopes: &str) -> String {
        let path = format!("/workspaces/{}/tokens", self.ws);
        let body = json!({"name": "agent", "scopes": scopes});
        let (s, j) = self
            .srv
            .call(Method::POST, &path, Some(session), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
        text(&j["token"])
    }

    /// Invite `email` with `role`; returns their session.
    pub(crate) async fn join(&self, email: &str, role: i64) -> String {
        let path = format!("/workspaces/{}/invitations", self.ws);
        let body = json!({"email": email, "role": role, "team_id": self.team});
        let (s, invitation) = self
            .srv
            .call(Method::POST, &path, Some(&self.owner), Some(body))
            .await;
        assert_eq!(s, 200, "{invitation}");
        // The invitation's secret is in its mail; then the sign-in mail.
        let secret = self.mail.next().await.token("inv_");
        let session = self.srv.sign_in(&self.mail, email).await;
        let body = Some(json!({"token": secret}));
        let (s, j) = self
            .srv
            .call(Method::POST, "/invitations/accept", Some(&session), body)
            .await;
        assert_eq!(s, 200, "{j}");
        session
    }

    pub(crate) async fn call(&self, key: &str, tool: &str, input: J) -> J {
        let body = json!({"workspace": self.ws, "input": input});
        let path = format!("/api/v1/ai/tools/{tool}");
        let (s, j) = self
            .srv
            .call(Method::POST, &path, Some(key), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
        j
    }

    /// Link pull request `pr` to issue `issue`.
    pub(crate) async fn link(&self, issue: usize, pr: i64) -> J {
        let input =
            json!({"issue": format!("ENG-{issue}"), "pull_request": format!("{REPO}#{pr}")});
        self.call(&self.key, LINK, input).await
    }

    async fn decide(&self, session: &str, approval: &J, body: J) -> (u16, J) {
        let path = format!(
            "/workspaces/{}/ai/approvals/{}",
            self.ws,
            approval.as_str().unwrap()
        );
        self.srv
            .call(Method::POST, &path, Some(session), Some(body))
            .await
    }

    pub(crate) async fn undo(&self, session: &str, call: &J) -> (u16, J) {
        let path = format!(
            "/workspaces/{}/ai/calls/{}/undo",
            self.ws,
            call.as_str().unwrap()
        );
        self.srv
            .call(Method::POST, &path, Some(session), None)
            .await
    }

    async fn rows(&self, model: ModelKind, issue: usize) -> Vec<Row> {
        self.srv
            .state
            .store
            .by_index(self.ws, model, "issue_id", self.issues[issue - 1])
            .await
            .unwrap()
    }

    async fn sql(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&self.srv.state.pg)
            .await
            .unwrap();
    }

    async fn read_pull(&self, key: &str, pr: i64) -> J {
        let input = json!({"pull_request": format!("{REPO}#{pr}")});
        self.call(key, "get_pull_request", input).await
    }

    pub(crate) async fn put_settings(&self, session: &str, body: J) -> (u16, J) {
        let path = format!("/workspaces/{}/ai/settings", self.ws);
        self.srv
            .call(Method::PUT, &path, Some(session), Some(body))
            .await
    }

    pub(crate) async fn rule(&self, rule: &str) {
        let body = json!({"enabled": true, "confirm_writes": false, "pull_request_access": rule});
        let (s, j) = self.put_settings(&self.owner, body).await;
        assert_eq!(s, 200, "{j}");
    }

    async fn overview(&self, session: &str) -> J {
        let path = format!("/workspaces/{}/ai", self.ws);
        let (s, j) = self.srv.call(Method::GET, &path, Some(session), None).await;
        assert_eq!(s, 200, "{j}");
        j
    }

    async fn account(&self, email: &str) -> Uuid {
        sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1")
            .bind(email)
            .fetch_one(&self.srv.state.pg)
            .await
            .unwrap()
    }

    /// Take `email` out of the workspace's teams, or out of the workspace altogether.
    pub(crate) async fn remove(&self, email: &str, from_the_workspace: bool) {
        let user = self.account(email).await;
        let rows = self
            .srv
            .state
            .store
            .by_index(self.ws, ModelKind::Membership, "user_id", user)
            .await
            .unwrap();
        for row in rows {
            if !from_the_workspace && row.id_field("team_id").is_none() {
                continue;
            }
            let system = sync_server::testkit::system_ctx(self.ws, self.me);
            let op = protocol::Op::Delete {
                model: ModelKind::Membership,
                id: row.id,
            };
            self.srv
                .state
                .engine
                .mutate(&system, sync_server::transaction(vec![op]))
                .await
                .unwrap();
        }
    }

    /// A run of `by`, going, that was asked about ENG-1.
    pub(crate) async fn a_run(&self, by: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO ai_runs (id, workspace_id, created_by, prompt, model, status)
             VALUES ($1, $2, $3, 'Tell me about ENG-1', 'm', 'running')",
        )
        .bind(id)
        .bind(self.ws)
        .bind(by)
        .execute(&self.srv.state.pg)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ai_messages (run_id, seq, role, content) VALUES ($1, 0, 'user', $2)",
        )
        .bind(id)
        .bind(json!([{"type": "text", "text": "Tell me about ENG-1"}]))
        .execute(&self.srv.state.pg)
        .await
        .unwrap();
        id
    }

    async fn rename(&self, issue: usize, title: &str) {
        self.edit(issue, json!({"title": title})).await;
    }

    pub(crate) async fn edit(&self, issue: usize, mut body: J) {
        let path = format!("/api/v1/issues/{}", self.issues[issue - 1]);
        body["workspace"] = json!(self.ws);
        let (s, j) = self
            .srv
            .call(Method::PATCH, &path, Some(&self.key), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_link_is_made_logged_and_undone(pool: PgPool) {
    let rig = rig(pool, 2).await;
    let read = rig
        .call(
            &rig.key,
            "get_pull_request",
            json!({"pull_request": "ACME/app#1"}),
        )
        .await;
    assert_eq!(read["result"]["title"], "change 1", "{read}");

    let done = rig.link(1, 1).await;
    assert_eq!(done["status"], "done", "{done}");
    let links = rig.rows(ModelKind::GitLink, 1).await;
    assert_eq!(links.len(), 1);
    assert_eq!((links[0].int("number"), links[0].str("repo")), (1, REPO));
    assert_eq!(links[0].get("closing"), Some(&Value::Bool(false)));
    let history = rig.rows(ModelKind::IssueHistory, 1).await;
    let said = history
        .iter()
        .find(|h| h.str("field") == GIT_HISTORY_FIELD)
        .unwrap();
    assert_eq!(
        said.str("to_value"),
        "pull request acme/app#1 (through an agent)"
    );
    assert_eq!(said.id_field("actor_id"), Some(rig.me));
    let seen = rig
        .call(&rig.key, "get_issue", json!({"issue": "eng-1"}))
        .await;
    assert_eq!(seen["result"]["links"][0]["number"], 1, "{seen}");

    // The log lists what was written, not what was read.
    let path = format!("/workspaces/{}/ai", rig.ws);
    let (_, overview) = rig
        .srv
        .call(Method::GET, &path, Some(&rig.owner), None)
        .await;
    assert_eq!(overview["calls"].as_array().unwrap().len(), 1, "{overview}");
    assert_eq!(overview["calls"][0]["can_undo"], true);
    // A key neither sees the log nor undoes.
    let (s, _) = rig.srv.call(Method::GET, &path, Some(&rig.key), None).await;
    assert_eq!(s, 403);
    assert_eq!(rig.undo(&rig.key, &done["call"]).await.0, 403);

    let (s, j) = rig.undo(&rig.owner, &done["call"]).await;
    assert_eq!(s, 200, "{j}");
    assert!(rig.rows(ModelKind::GitLink, 1).await.is_empty());
    assert_eq!(rig.undo(&rig.owner, &done["call"]).await.0, 409);

    // A link that changed since is left alone.
    let second = rig.link(2, 2).await;
    let link = rig.rows(ModelKind::GitLink, 2).await.remove(0);
    let op = protocol::Op::Update {
        model: ModelKind::GitLink,
        id: link.id,
        fields: [("state".to_string(), Value::Int(GIT_MERGED))].into(),
    };
    let system = sync_server::testkit::system_ctx(rig.ws, rig.me);
    rig.srv
        .state
        .engine
        .mutate(&system, sync_server::transaction(vec![op]))
        .await
        .unwrap();
    let (s, j) = rig.undo(&rig.owner, &second["call"]).await;
    assert_eq!(s, 409, "{j}");
    assert_eq!(rig.rows(ModelKind::GitLink, 2).await.len(), 1);

    // Wrong input fails and says why; an unknown tool is not there.
    let bad = rig
        .call(
            &rig.key,
            LINK,
            json!({"issue": "ENG-9", "pull_request": "acme/app#1"}),
        )
        .await;
    assert_eq!(bad["status"], "failed", "{bad}");
    let bad = rig
        .call(
            &rig.key,
            LINK,
            json!({"issue": "ENG-1", "pull_request": "other/repo#1"}),
        )
        .await;
    assert!(
        bad["problem"]
            .as_str()
            .unwrap()
            .contains("no GitHub connection"),
        "{bad}"
    );
    let bad = rig
        .call(
            &rig.key,
            LINK,
            json!({"issue": "ENG-1", "pull_request": "acme/app#1", "x": 1}),
        )
        .await;
    assert_eq!(bad["status"], "failed");
}

#[sqlx::test(migrations = "../../migrations")]
async fn parallel_calls_are_counted_one_by_one(pool: PgPool) {
    let rig = rig(pool, 12).await;
    let calls = (1..=12).map(|n| rig.link(n, n as i64));
    let answers = futures::future::join_all(calls).await;
    let with = |status: &str| answers.iter().filter(|a| a["status"] == status).count();
    // Five rows for one key in an hour; the rest wait for a person.
    assert_eq!((with("done"), with("waiting")), (5, 7), "{answers:?}");
    let waiting = answers.iter().find(|a| a["status"] == "waiting").unwrap();
    assert!(
        waiting["approve_at"]
            .as_str()
            .unwrap()
            .ends_with("/app/acme/settings/agents")
    );
    let mut linked = 0;
    for n in 1..=12 {
        linked += rig.rows(ModelKind::GitLink, n).await.len();
    }
    assert_eq!(linked, 5);

    // Another key of the same person has its own five, until the person's twenty an hour.
    let other = rig.key_for(&rig.owner, "read,write").await;
    for n in 6..=10 {
        let input = json!({"issue": format!("ENG-{n}"), "pull_request": format!("{REPO}#{n}")});
        let done = rig.call(&other, LINK, input).await;
        assert_eq!(done["status"], "done", "{done}");
    }
    sqlx::query("UPDATE ai_writes SET rows = 4")
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    let third = rig.key_for(&rig.owner, "read,write").await;
    let input = json!({"issue": "ENG-11", "pull_request": format!("{REPO}#11")});
    let waits = rig.call(&third, LINK, input).await;
    assert_eq!(waits["status"], "waiting", "{waits}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_leaves_waits_for_the_right_person_and_happens_once(pool: PgPool) {
    let rig = rig(pool, 2).await;
    let input = json!({
        "issue": "ENG-1", "pull_request": format!("{REPO}#1"), "comment": "Tracked in ENG-1."
    });
    let asked = rig.call(&rig.key, LINK, input.clone()).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
    assert!(
        asked["summary"]
            .as_str()
            .unwrap()
            .contains("cannot be undone")
    );
    assert!(rig.rows(ModelKind::GitLink, 1).await.is_empty());
    assert!(rig.fake.comments(REPO, 1).is_empty());

    let approval = &asked["approval"];
    let yes = json!({"approve": true});
    // Not the key itself, not another member, not a batch of something external.
    assert_eq!(rig.decide(&rig.key, approval, yes.clone()).await.0, 403);
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    assert_eq!(rig.decide(&bob, approval, yes.clone()).await.0, 403);
    let batch = json!({"approve": true, "batch": 10});
    assert_eq!(rig.decide(&rig.owner, approval, batch).await.0, 409);

    let (s, decided) = rig.decide(&rig.owner, approval, yes.clone()).await;
    assert_eq!(s, 200, "{decided}");
    assert_eq!(decided["call"]["status"], "done", "{decided}");
    assert_eq!(rig.fake.comments(REPO, 1).len(), 1);
    assert_eq!(rig.rows(ModelKind::GitLink, 1).await.len(), 1);
    // Used once.
    assert_eq!(rig.decide(&rig.owner, approval, yes.clone()).await.0, 404);
    let state = format!(
        "/api/v1/ai/calls/{}?workspace={}",
        asked["call"].as_str().unwrap(),
        rig.ws
    );
    let (_, later) = rig
        .srv
        .call(Method::GET, &state, Some(&rig.key), None)
        .await;
    assert_eq!(later["status"], "done", "{later}");
    assert_eq!(rig.fake.comments(REPO, 1).len(), 1);

    // Rejected: nothing happens.
    let second = json!({
        "issue": "ENG-2", "pull_request": format!("{REPO}#2"), "comment": "No."
    });
    let asked = rig.call(&rig.key, LINK, second).await;
    let (s, decided) = rig
        .decide(&rig.owner, &asked["approval"], json!({"approve": false}))
        .await;
    assert_eq!(s, 200, "{decided}");
    assert_eq!(decided["call"]["status"], "rejected");
    assert!(rig.fake.comments(REPO, 2).is_empty());
    assert!(rig.rows(ModelKind::GitLink, 2).await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_can_let_agents_link_and_comment_without_asking(pool: PgPool) {
    let rig = rig(pool, 7).await;
    let on = json!({"enabled": true, "confirm_writes": false, "link_without_approval": true});
    let (s, j) = rig.put_settings(&rig.owner, on).await;
    assert_eq!(s, 200, "{j}");
    // A change that does not name it keeps it.
    rig.rule("github_teams").await;
    assert_eq!(
        rig.overview(&rig.owner).await["settings"]["link_without_approval"],
        true
    );
    // With a comment, and past a key's five an hour: all at once.
    for n in 1..=6 {
        let input = json!({
            "issue": format!("ENG-{n}"), "pull_request": format!("{REPO}#{n}"),
            "comment": "Tracked."
        });
        let done = rig.call(&rig.key, LINK, input).await;
        assert_eq!(done["status"], "done", "{done}");
        assert_eq!(rig.fake.comments(REPO, n).len(), 1);
    }
    // Approving every change is the stricter choice and holds.
    let every = json!({"enabled": true, "confirm_writes": true});
    assert_eq!(rig.put_settings(&rig.owner, every).await.0, 200);
    let asked = rig.link(7, 7).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_approval_does_not_outlive_what_it_showed(pool: PgPool) {
    let rig = rig(pool, 4).await;
    rig.sql(
        "INSERT INTO ai_settings (workspace_id, enabled, confirm_writes, updated_by)
         SELECT workspace_id, true, true, workspace_id FROM workspaces_index",
    )
    .await;
    // The issue changes between asking and approving.
    let asked = rig.link(1, 1).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
    rig.rename(1, "Something else entirely").await;
    let yes = json!({"approve": true});
    let (s, stale) = rig
        .decide(&rig.owner, &asked["approval"], yes.clone())
        .await;
    assert_eq!(s, 200, "{stale}");
    assert_eq!(stale["decided"], "changed", "{stale}");
    assert!(rig.rows(ModelKind::GitLink, 1).await.is_empty());
    // The new one shows it as it is, and works.
    let (s, decided) = rig
        .decide(&rig.owner, &stale["approval"], yes.clone())
        .await;
    assert_eq!(s, 200, "{decided}");
    assert_eq!(decided["call"]["status"], "done", "{decided}");
    assert!(
        rig.rows(ModelKind::GitLink, 1).await.len() == 1,
        "linked after the second look"
    );

    // What the approval does not name moves on: it still holds.
    let asked = rig.link(4, 4).await;
    rig.edit(4, json!({"priority": 1})).await;
    let (_, decided) = rig
        .decide(&rig.owner, &asked["approval"], yes.clone())
        .await;
    assert_eq!(decided["call"]["status"], "done", "{decided}");

    // The pull request changes: the same.
    let asked = rig.link(2, 2).await;
    rig.fake.put_pull(REPO, Pull::open(2, "retitled", "b2"));
    let (_, stale) = rig
        .decide(&rig.owner, &asked["approval"], yes.clone())
        .await;
    assert_eq!(stale["decided"], "changed", "{stale}");

    // Too late.
    let asked = rig.link(3, 3).await;
    rig.sql(
        "UPDATE ai_approvals SET expires_at = now() - interval '1 second' WHERE status = 'pending'",
    )
    .await;
    let (s, j) = rig.decide(&rig.owner, &asked["approval"], yes).await;
    assert!(s == 409 || s == 404, "{s} {j}");
    assert!(rig.rows(ModelKind::GitLink, 3).await.is_empty());
    let expired: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ai_tool_calls WHERE status = 'expired'")
            .fetch_one(&rig.srv.state.pg)
            .await
            .unwrap();
    assert!(expired >= 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nothing_is_written_without_the_right_to(pool: PgPool) {
    let rig = rig(pool, 2).await;
    let input = json!({"issue": "ENG-1", "pull_request": format!("{REPO}#1")});
    // A key that may only read.
    let reader = rig.key_for(&rig.owner, "read").await;
    let no = rig.call(&reader, LINK, input.clone()).await;
    assert_eq!(no["status"], "refused", "{no}");
    // A guest, whatever the key says.
    let guest = rig.join("gil@example.test", ROLE_GUEST).await;
    let guests = rig.key_for(&guest, "read,write,comment").await;
    let no = rig.call(&guests, LINK, input.clone()).await;
    assert_eq!(no["status"], "refused", "{no}");
    let no = rig
        .call(
            &guests,
            "get_pull_request",
            json!({"pull_request": "acme/app#1"}),
        )
        .await;
    assert_eq!(no["status"], "refused", "{no}");

    // Rights are read again when approved: a member who left cannot have it done for them.
    let member = rig.join("mia@example.test", ROLE_MEMBER).await;
    let members = rig.key_for(&member, "read,write,comment").await;
    let mut commented = input.clone();
    commented["comment"] = json!("From Mia.");
    let asked = rig.call(&members, LINK, commented).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
    rig.remove("mia@example.test", true).await;
    let (s, j) = rig
        .decide(&rig.owner, &asked["approval"], json!({"approve": true}))
        .await;
    assert_eq!(s, 403, "{j}");
    assert!(rig.fake.comments(REPO, 1).is_empty());
    assert!(rig.rows(ModelKind::GitLink, 1).await.is_empty());

    // Switched off: nothing at all, and only an admin switches it.
    let path = format!("/workspaces/{}/ai/settings", rig.ws);
    let off = json!({"enabled": false, "confirm_writes": false});
    let (s, _) = rig
        .srv
        .call(Method::PUT, &path, Some(&guest), Some(off.clone()))
        .await;
    assert_eq!(s, 403);
    let (s, j) = rig
        .srv
        .call(Method::PUT, &path, Some(&rig.owner), Some(off))
        .await;
    assert_eq!(s, 200, "{j}");
    let no = rig.call(&rig.key, LINK, input).await;
    assert_eq!(no["status"], "refused", "{no}");
    assert!(rig.rows(ModelKind::GitLink, 1).await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_batch_covers_its_run_and_tool_for_a_while(pool: PgPool) {
    let rig = rig(pool, 8).await;
    let st = &rig.srv.state;
    rig.sql(
        "INSERT INTO ai_settings (workspace_id, enabled, confirm_writes, updated_by)
         SELECT workspace_id, true, true, workspace_id FROM workspaces_index",
    )
    .await;
    let run = async || {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO ai_runs (id, workspace_id, created_by, prompt, model, status)
             VALUES ($1, $2, $3, 'p', 'm', 'running')",
        )
        .bind(id)
        .bind(rig.ws)
        .bind(rig.me)
        .execute(&st.pg)
        .await
        .unwrap();
        id
    };
    let (first, second) = (run().await, run().await);
    let in_run = async |run: Uuid, n: i64, comment: bool| {
        let mut input = json!({"issue": format!("ENG-{n}"), "pull_request": format!("{REPO}#{n}")});
        if comment {
            input["comment"] = json!("hello");
        }
        let call = NewCall {
            id: Uuid::now_v7(),
            workspace: rig.ws,
            on_behalf_of: rig.me,
            grant: Grant {
                read: true,
                write: true,
            },
            run: Some(run),
            token: None,
            app_grant: None,
            tool: LINK.into(),
            input,
            model_ref: None,
        };
        let id = call.id;
        (id, calls::start(st, call).await.unwrap())
    };
    let approval = |state: &CallState| match state {
        CallState::Waiting { approval, .. } => json!(approval),
        other => panic!("{other:?}"),
    };

    let (call, state) = in_run(first, 1, false).await;
    let (s, j) = rig
        .decide(
            &rig.owner,
            &approval(&state),
            json!({"approve": true, "batch": 2}),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    // A run carries its own calls on.
    assert!(j["call"].is_null(), "{j}");
    assert!(matches!(
        calls::advance(st, call).await.unwrap(),
        CallState::Done { .. }
    ));
    // The run's workflow is told.
    let told: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM workflow_outbox WHERE workflow = 'AgentRun' AND signal = 'decided'",
    )
    .fetch_one(&st.pg)
    .await
    .unwrap();
    assert_eq!(told, 1);

    // Two more of this tool in this run, nothing that leaves, nothing in another run.
    assert!(matches!(
        in_run(first, 2, true).await.1,
        CallState::Waiting { .. }
    ));
    assert!(matches!(
        in_run(second, 3, false).await.1,
        CallState::Waiting { .. }
    ));
    assert!(matches!(
        in_run(first, 4, false).await.1,
        CallState::Done { .. }
    ));
    assert!(matches!(
        in_run(first, 5, false).await.1,
        CallState::Done { .. }
    ));
    assert!(matches!(
        in_run(first, 6, false).await.1,
        CallState::Waiting { .. }
    ));
    // What a batch writes is counted.
    let counted: i64 = sqlx::query_scalar("SELECT sum(rows) FROM ai_writes WHERE run_id = $1")
        .bind(first)
        .fetch_one(&st.pg)
        .await
        .unwrap();
    assert_eq!(counted, 3);

    // A batch ends with its time.
    let (_, state) = in_run(second, 7, false).await;
    let (s, _) = rig
        .decide(
            &rig.owner,
            &approval(&state),
            json!({"approve": true, "batch": 500}),
        )
        .await;
    assert_eq!(s, 200);
    let capped: i32 = sqlx::query_scalar("SELECT rows_left FROM ai_grants WHERE run_id = $1")
        .bind(second)
        .fetch_one(&st.pg)
        .await
        .unwrap();
    assert_eq!(capped, 50);
    rig.sql("UPDATE ai_grants SET expires_at = now() - interval '1 second'")
        .await;
    assert!(matches!(
        in_run(second, 8, false).await.1,
        CallState::Waiting { .. }
    ));
}

#[sqlx::test(migrations = "../../migrations")]
async fn pull_requests_are_reached_as_the_workspace_decides(pool: PgPool) {
    let rig = rig(pool, 4).await;
    let mia = rig.join("mia@example.test", ROLE_MEMBER).await;
    let mias = rig.key_for(&mia, "read,write,comment").await;
    let gil = rig.join("gil@example.test", ROLE_GUEST).await;
    let gils = rig.key_for(&gil, "read,write,comment").await;
    let link = |issue: i64| json!({"issue": format!("ENG-{issue}"), "pull_request": format!("{REPO}#{issue}")});
    let refused = |answer: &J, why: &str| {
        assert_eq!(answer["status"], "refused", "{answer}");
        assert!(
            answer["problem"].as_str().unwrap().contains(why),
            "{answer}"
        );
    };

    // As it comes: members of a team GitHub is on for. Mia is in one.
    assert_eq!(
        rig.overview(&rig.owner).await["settings"]["pull_request_access"],
        "github_teams"
    );
    assert_eq!(rig.read_pull(&mias, 1).await["status"], "done");
    assert_eq!(rig.call(&mias, LINK, link(1)).await["status"], "done");
    refused(&rig.read_pull(&gils, 1).await, "only members");
    // GitHub off for the team: neither reading nor linking, and nothing is said of what there is.
    rig.sql("UPDATE github_team_rules SET enabled = false")
        .await;
    refused(&rig.read_pull(&mias, 2).await, "a team with GitHub");
    refused(&rig.call(&mias, LINK, link(2)).await, "a team with GitHub");
    let unknown = json!({"pull_request": "other/repo#1"});
    refused(
        &rig.call(&mias, "get_pull_request", unknown).await,
        "a team with GitHub",
    );
    assert!(rig.rows(ModelKind::GitLink, 2).await.is_empty());
    // An admin always may, and the issue itself stays readable to Mia.
    assert_eq!(rig.read_pull(&rig.key, 2).await["status"], "done");
    let issue = rig
        .call(&mias, "get_issue", json!({"issue": "ENG-1"}))
        .await;
    assert_eq!(issue["status"], "done", "{issue}");

    // Only an admin changes the rule, and only to a rule there is.
    let body = json!({"enabled": true, "confirm_writes": false, "pull_request_access": "members"});
    assert_eq!(rig.put_settings(&mia, body.clone()).await.0, 403);
    assert_eq!(rig.put_settings(&mias, body.clone()).await.0, 403);
    let wrong = json!({"enabled": true, "confirm_writes": false, "pull_request_access": "all"});
    assert!(rig.put_settings(&rig.owner, wrong).await.0 >= 400);
    rig.rule("members").await;
    assert_eq!(rig.read_pull(&mias, 2).await["status"], "done");
    refused(&rig.read_pull(&gils, 2).await, "only members");
    // Left out, the rule stays.
    let without = json!({"enabled": true, "confirm_writes": false});
    assert_eq!(rig.put_settings(&rig.owner, without).await.0, 200);
    assert_eq!(
        rig.overview(&mia).await["settings"]["pull_request_access"],
        "members"
    );

    // The rule is read again when an approved call is about to happen.
    let mut commented = link(3);
    commented["comment"] = json!("From Mia.");
    let asked = rig.call(&mias, LINK, commented).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
    rig.rule("admins").await;
    let yes = json!({"approve": true});
    let (s, j) = rig.decide(&rig.owner, &asked["approval"], yes).await;
    assert_eq!(s, 403, "{j}");
    assert!(rig.fake.comments(REPO, 3).is_empty());
    assert!(rig.rows(ModelKind::GitLink, 3).await.is_empty());
    refused(&rig.read_pull(&mias, 3).await, "only admins");
    assert_eq!(rig.read_pull(&rig.key, 3).await["status"], "done");

    // A run is held to the same rule.
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.account("mia@example.test").await,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(rig.a_run(rig.me).await),
        token: None,
        app_grant: None,
        tool: "get_pull_request".into(),
        input: json!({"pull_request": format!("{REPO}#4")}),
        model_ref: None,
    };
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    assert!(
        matches!(&state, CallState::Refused { problem } if problem.contains("only admins")),
        "{state:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_outside_the_team_is_not_shown_its_issues(pool: PgPool) {
    let rig = rig(pool, 2).await;
    let ann = rig.join("ann@example.test", ROLE_ADMIN).await;
    rig.remove("ann@example.test", false).await;
    // The owner has an agent link one pull request, ask to comment on another, and read an
    // issue in a run.
    assert_eq!(rig.link(1, 1).await["status"], "done");
    let commented = json!({
        "issue": "ENG-2", "pull_request": format!("{REPO}#2"), "comment": "About ENG-2."
    });
    let asked = rig.call(&rig.key, LINK, commented).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
    let run = rig.a_run(rig.me).await;
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: false,
        },
        run: Some(run),
        token: None,
        app_grant: None,
        tool: "get_issue".into(),
        input: json!({"issue": "ENG-1"}),
        model_ref: None,
    };
    calls::start(&rig.srv.state, call).await.unwrap();

    let theirs = rig.overview(&rig.owner).await;
    assert!(theirs.to_string().contains("Issue 1"), "{theirs}");
    assert_eq!(theirs["runs"][0]["prompt"], "Tell me about ENG-1");

    // The admin sees that it happened, not what it says.
    let seen = rig.overview(&ann).await;
    let text = seen.to_string();
    assert!(
        !text.contains("Issue 1") && !text.contains("About ENG-2"),
        "{seen}"
    );
    assert!(!text.contains("Tell me about"), "{seen}");
    assert_eq!(seen["calls"][0]["hidden"], true, "{seen}");
    assert_eq!(seen["calls"][0]["can_undo"], false);
    assert_eq!(seen["approvals"][0]["hidden"], true, "{seen}");
    let path = format!("/workspaces/{}/ai/runs/{run}", rig.ws);
    let (s, detail) = rig.srv.call(Method::GET, &path, Some(&ann), None).await;
    assert_eq!(s, 200, "{detail}");
    assert_eq!(detail["hidden"], true, "{detail}");
    assert_eq!(detail["said"], json!([]));
    let (_, own) = rig
        .srv
        .call(Method::GET, &path, Some(&rig.owner), None)
        .await;
    assert_eq!(own["said"][0]["text"], "Tell me about ENG-1", "{own}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_sets_limits_within_the_operators_maximums(pool: PgPool) {
    let rig = rig(pool, 5).await;
    let mia = rig.join("mia@example.test", ROLE_MEMBER).await;
    let set = |limits: J| json!({"enabled": true, "confirm_writes": false, "limits": limits});
    let listed = async |key: &str| {
        let overview = rig.overview(&rig.owner).await;
        let limits = overview["settings"]["limits"].as_array().unwrap().clone();
        limits.into_iter().find(|l| l["key"] == key).unwrap()
    };

    let rows = listed("run_rows").await;
    assert_eq!(
        rows,
        json!({"key": "run_rows", "value": 5, "own": null, "default": 5, "min": 0, "max": 5})
    );
    // Not a member, not above the maximum, not below the least, not an unknown name.
    assert_eq!(
        rig.put_settings(&mia, set(json!({"run_rows": 1}))).await.0,
        403
    );
    for wrong in [
        json!({"run_rows": 6}),
        json!({"run_cost_cents": 0}),
        json!({"run_dollars": 1}),
        json!({"run_rows": 1, "run_turns": 21}),
    ] {
        let (s, j) = rig.put_settings(&rig.owner, set(wrong.clone())).await;
        assert_eq!(s, 400, "{wrong}: {j}");
    }
    assert_eq!(listed("run_rows").await["own"], J::Null, "nothing was kept");

    let tighter = json!({"run_rows": 1, "batch_rows": 3, "run_cost_cents": 25});
    let (s, j) = rig.put_settings(&rig.owner, set(tighter)).await;
    assert_eq!(s, 200, "{j}");
    // One more is left as it was, one goes back to the default.
    let (s, j) = rig
        .put_settings(&rig.owner, set(json!({"run_cost_cents": null})))
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(listed("run_cost_cents").await["value"], 200);
    assert_eq!(listed("run_rows").await["own"], 1);
    assert_eq!(rig.overview(&rig.owner).await["settings"]["per_run"], 1);

    // The gate goes by them: one row for the key, then a person, whose batch is capped.
    assert_eq!(rig.link(1, 1).await["status"], "done");
    assert_eq!(rig.link(2, 2).await["status"], "waiting");
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(rig.a_run(rig.me).await),
        token: None,
        app_grant: None,
        tool: LINK.into(),
        input: json!({"issue": "ENG-3", "pull_request": format!("{REPO}#3")}),
        model_ref: None,
    };
    let run = call.run;
    assert!(matches!(
        calls::start(&rig.srv.state, call).await.unwrap(),
        CallState::Done { .. }
    ));
    let second = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run,
        token: None,
        app_grant: None,
        tool: LINK.into(),
        input: json!({"issue": "ENG-4", "pull_request": format!("{REPO}#4")}),
        model_ref: None,
    };
    let CallState::Waiting { approval, .. } = calls::start(&rig.srv.state, second).await.unwrap()
    else {
        panic!("the second row of a run waits");
    };
    let batch = json!({"approve": true, "batch": 50});
    assert_eq!(rig.decide(&rig.owner, &json!(approval), batch).await.0, 200);
    let capped: i32 = sqlx::query_scalar("SELECT rows_left FROM ai_grants")
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    assert_eq!(capped, 3);
}
