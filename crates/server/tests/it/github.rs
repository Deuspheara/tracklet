//! The GitHub integration end to end (real axum + Postgres) with locally signed deliveries:
//! setting it up, refusing what is not signed, replayed, oversized or flooding, and what pushes
//! and pull requests do to the issues of enabled teams only.
use bus::MemoryBus;
use hmac::{Hmac, KeyInit, Mac};
use model::*;
use protocol::Op;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::{AppState, config::Config, router, state_from_pool, webhook_router};
use sha2::Sha256;
use sqlx::PgPool;
use std::net::SocketAddr;
use std::sync::Arc;
use sync_server::testkit::{system_ctx, tx};
use sync_server::{Store, default_team_ops};
use uuid::Uuid;

struct Srv {
    st: AppState,
    base: String,
    hooks_base: String,
    http: reqwest::Client,
    owner: String,
    /// The owner's user id.
    me: Uuid,
    ws: Uuid,
    team: Uuid,
    /// A second team, never enabled unless a test says so.
    ops: Uuid,
}

async fn serve(app: axum::Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

fn text(v: &J) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_string()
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

/// A connected webhook.
struct Hook {
    path: String,
    secret: String,
}

async fn start(pool: PgPool, change: impl Fn(&mut Config)) -> Srv {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    cfg.rate_limit_per_sec = 10_000.0;
    cfg.public_url = "https://tracklet.example.com".into();
    cfg.webhook_public_url = None;
    cfg.secret_key = Some("test-key-test-key-test-key-test-key".into());
    change(&mut cfg);
    let st = state_from_pool(cfg, pool, Arc::new(MemoryBus::new()), None).unwrap();
    let base = serve(router(st.clone())).await;
    let hooks_base = serve(webhook_router(st.clone())).await;
    let mut srv = Srv {
        st,
        base,
        hooks_base,
        http: reqwest::Client::new(),
        owner: String::new(),
        me: Uuid::nil(),
        ws: Uuid::nil(),
        team: Uuid::nil(),
        ops: Uuid::now_v7(),
    };
    srv.owner = srv.login("ada@example.com").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&srv.owner), None).await;
    srv.me = text(&me["id"]).parse().unwrap();
    let (s, ws) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&srv.owner),
            Some(json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"})),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    srv.ws = text(&ws["id"]).parse().unwrap();
    srv.team = text(&ws["team_id"]).parse().unwrap();
    srv.system(default_team_ops(srv.ops, "Operations", "OPS", 0, &[]))
        .await;
    srv
}

impl Srv {
    async fn call(&self, m: Method, path: &str, tok: Option<&str>, body: Option<J>) -> (u16, J) {
        let mut r = self.http.request(m, format!("{}{path}", self.base));
        if let Some(t) = tok {
            r = r.bearer_auth(t);
        }
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
    }

    async fn login(&self, email: &str) -> String {
        let body = Some(json!({ "email": email }));
        let (s, j) = self.call(Method::POST, "/auth/dev-login", None, body).await;
        assert_eq!(s, 200, "{j}");
        text(&j["session_token"])
    }

    fn github_path(&self, tail: &str) -> String {
        format!("/workspaces/{}/github{tail}", self.ws)
    }

    async fn admin(&self, m: Method, tail: &str, body: Option<J>) -> (u16, J) {
        self.call(m, &self.github_path(tail), Some(&self.owner), body)
            .await
    }

    async fn connect(&self) -> Hook {
        let (s, j) = self.admin(Method::POST, "", None).await;
        assert_eq!(s, 200, "{j}");
        let url = text(&j["webhook_url"]);
        Hook {
            path: url
                .strip_prefix("https://tracklet.example.com")
                .unwrap()
                .to_string(),
            secret: text(&j["secret"]),
        }
    }

    async fn enable(&self, team: Uuid, extra: J) -> J {
        let mut body = json!({ "enabled": true });
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().cloned().unwrap_or_default());
        let (s, j) = self
            .admin(Method::PUT, &format!("/teams/{team}"), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
        j
    }

    /// Post `body` to the webhook with these headers.
    async fn post(
        &self,
        base: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> (u16, J) {
        let mut r = self.http.post(format!("{base}{path}")).body(body);
        for (k, v) in headers {
            r = r.header(*k, *v);
        }
        let resp = r.send().await.unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
    }

    /// A delivery as GitHub sends it.
    async fn deliver(&self, hook: &Hook, event: &str, body: &J) -> (u16, J) {
        let bytes = body.to_string().into_bytes();
        let signature = sign(&hook.secret, &bytes);
        let headers = [
            ("content-type", "application/json"),
            ("x-github-event", event),
            ("x-hub-signature-256", signature.as_str()),
        ];
        self.post(&self.hooks_base, &hook.path, &headers, bytes)
            .await
    }

    /// A delivery that must be accepted; returns (linked, moved).
    async fn ok(&self, hook: &Hook, event: &str, body: &J) -> (i64, i64) {
        let (s, j) = self.deliver(hook, event, body).await;
        assert_eq!(s, 200, "{j}");
        (
            j["linked"].as_i64().unwrap_or(0),
            j["moved"].as_i64().unwrap_or(0),
        )
    }

    async fn system(&self, ops: Vec<Op>) {
        let owner = Uuid::now_v7();
        let r = self
            .st
            .engine
            .mutate(&system_ctx(self.ws, owner), tx(ops))
            .await
            .unwrap();
        assert!(matches!(r, protocol::ServerMsg::Ack { .. }), "{r:?}");
    }

    /// The default status `n` of `team`: backlog, todo, in progress, done, canceled.
    fn state(team: Uuid, n: usize) -> Uuid {
        Uuid::new_v5(&NS, format!("{team}/state/{n}").as_bytes())
    }

    /// A new issue in Todo; returns its id.
    async fn issue(&self, team: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let f = sync_server::testkit::new_issue_fields(
            team,
            Srv::state(team, 1),
            self.me,
            "An issue",
            "a0",
        );
        self.system(vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: f,
        }])
        .await;
        id
    }

    /// Which default status the issue is in.
    async fn at(&self, issue: Uuid) -> usize {
        let row = self
            .st
            .store
            .get(self.ws, ModelKind::Issue, issue)
            .await
            .unwrap()
            .unwrap();
        let team = row.id_field("team_id").unwrap();
        (0..5)
            .find(|n| row.id_field("state_id") == Some(Srv::state(team, *n)))
            .expect("a default status")
    }

    async fn rows(&self, model: ModelKind, issue: Uuid) -> Vec<Row> {
        self.st
            .store
            .by_index(self.ws, model, "issue_id", issue)
            .await
            .unwrap()
    }

    async fn links(&self, issue: Uuid) -> Vec<GitLink> {
        let mut v: Vec<GitLink> = self
            .rows(ModelKind::GitLink, issue)
            .await
            .iter()
            .map(|r| r.to_entity().expect("a link"))
            .collect();
        v.sort_by_key(|l| (l.kind, l.number));
        v
    }
}

/// A `pull_request` payload.
fn pull(action: &str, number: i64, title: &str, body: &str, state: &str, minute: u32) -> J {
    let merged = state == "merged";
    json!({
        "action": action,
        "repository": {"full_name": "acme/app", "default_branch": "main"},
        "pull_request": {
            "number": number, "title": title, "body": body,
            "state": if merged || state == "closed" { "closed" } else { "open" },
            "draft": state == "draft", "merged": merged,
            "merged_at": if merged { J::from("2026-03-01T10:00:00Z") } else { J::Null },
            "updated_at": format!("2026-03-01T10:{minute:02}:00Z"),
            "head": {"ref": format!("work-{number}"), "repo": {"full_name": "acme/app"}},
        },
    })
}

fn push(branch: &str, commits: &[(char, &str)]) -> J {
    json!({
        "ref": format!("refs/heads/{branch}"),
        "repository": {"full_name": "acme/app", "default_branch": "main"},
        "commits": commits.iter().map(|(c, m)| json!({
            "id": c.to_string().repeat(40), "message": m,
        })).collect::<Vec<_>>(),
    })
}

const BACKLOG_TODO_PROGRESS_DONE: [usize; 4] = [0, 1, 2, 3];

#[sqlx::test(migrations = "../../migrations")]
async fn the_secret_is_shown_once_and_only_admins_signed_in_manage_it(pool: PgPool) {
    let srv = start(pool.clone(), |_| {}).await;
    let (s, j) = srv.admin(Method::GET, "", None).await;
    assert_eq!(
        (s, &j["connected"], &j["configured"]),
        (200, &J::Bool(false), &J::Bool(true))
    );
    let hook = srv.connect().await;
    assert!(hook.secret.starts_with("ghwh_"));
    assert_eq!(srv.admin(Method::POST, "", None).await.0, 409);
    let (s, j) = srv.admin(Method::GET, "", None).await;
    assert_eq!(s, 200);
    assert!(!j.to_string().contains(&hook.secret), "{j}");
    assert_eq!(j["local_only"], false);
    assert_eq!(j["teams"].as_array().unwrap().len(), 2);
    assert!(
        j["teams"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["enabled"] == false)
    );
    // Nothing stored can sign a delivery.
    let salt: Vec<u8> = sqlx::query_scalar("SELECT secret_salt FROM github_integrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(salt.len(), 32);
    assert!(
        !hook
            .secret
            .contains(&salt.iter().map(|b| format!("{b:02x}")).collect::<String>())
    );
    // Defaults of a team, then a rule that does not move on review.
    let rule = srv.enable(srv.team, json!({})).await;
    assert_eq!(rule["on_start"], json!(Srv::state(srv.team, 2)));
    assert_eq!(rule["on_merge"], json!(Srv::state(srv.team, 3)));
    let rule = srv.enable(srv.team, json!({"on_review": null})).await;
    assert_eq!(rule["on_review"], J::Null);
    assert_eq!(rule["on_start"], json!(Srv::state(srv.team, 2)));
    for bad in [Srv::state(srv.ops, 2), Srv::state(srv.team, 4)] {
        let (s, _) = srv
            .admin(
                Method::PUT,
                &format!("/teams/{}", srv.team),
                Some(json!({"enabled": true, "on_merge": bad})),
            )
            .await;
        assert_eq!(s, 400, "another team's status, or canceled");
    }
    // A member, and an admin's API token, may not.
    let (s, inv) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", srv.ws),
            Some(&srv.owner),
            Some(json!({"email": "mel@example.com", "role": ROLE_MEMBER})),
        )
        .await;
    assert_eq!(s, 200, "{inv}");
    let member = srv.login("mel@example.com").await;
    let accept = Some(json!({"token": inv["token"]}));
    srv.call(Method::POST, "/invitations/accept", Some(&member), accept)
        .await;
    let path = srv.github_path("");
    assert_eq!(
        srv.call(Method::GET, &path, Some(&member), None).await.0,
        403
    );
    let (s, token) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/tokens", srv.ws),
            Some(&srv.owner),
            Some(json!({"name": "script", "scopes": "read write"})),
        )
        .await;
    assert_eq!(s, 200, "{token}");
    let script = text(&token["token"]);
    assert_eq!(
        srv.call(Method::GET, &path, Some(&script), None).await.0,
        403
    );
    assert_eq!(srv.call(Method::GET, &path, None, None).await.0, 401);
}

/// An address, the headers sent to it and the status expected back.
type Refused<'a> = (&'a str, Vec<(&'a str, &'a str)>, u16);

#[sqlx::test(migrations = "../../migrations")]
async fn only_signed_json_of_a_known_hook_is_read(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    srv.enable(srv.team, json!({})).await;
    let issue = srv.issue(srv.team).await;
    let ping = json!({"zen": "hello"});
    assert_eq!(srv.deliver(&hook, "ping", &ping).await.0, 200);
    let body = pull("opened", 1, "ENG-1 fix", "", "open", 1)
        .to_string()
        .into_bytes();
    let good = sign(&hook.secret, &body);
    let wrong = sign("ghwh_guess", &body);
    let json_type = ("content-type", "application/json");
    let event = ("x-github-event", "pull_request");
    let signed = ("x-hub-signature-256", good.as_str());
    let at = srv.hooks_base.clone();
    let other = format!("/webhooks/github/{}", Uuid::new_v4());
    let cases: [Refused; 6] = [
        (&other, vec![json_type, event, signed], 404),
        (
            "/webhooks/github/nonsense",
            vec![json_type, event, signed],
            404,
        ),
        (&hook.path, vec![json_type, event], 401),
        (
            &hook.path,
            vec![json_type, event, ("x-hub-signature-256", &wrong)],
            401,
        ),
        (
            &hook.path,
            vec![
                ("content-type", "application/x-www-form-urlencoded"),
                event,
                signed,
            ],
            415,
        ),
        (&hook.path, vec![json_type, signed], 400),
    ];
    for (path, headers, want) in cases {
        let (s, j) = srv.post(&at, path, &headers, body.clone()).await;
        assert_eq!(s, want, "{path} {headers:?} {j}");
    }
    // A signature is of the exact bytes.
    let mut tampered = body.clone();
    tampered.push(b' ');
    let (s, _) = srv
        .post(&at, &hook.path, &[json_type, event, signed], tampered)
        .await;
    assert_eq!(s, 401);
    assert!(srv.links(issue).await.is_empty());
    let (_, status) = srv.admin(Method::GET, "", None).await;
    assert!(status["rejected_at"].is_i64(), "{status}");
    assert_eq!(status["last_delivery"], "ping");
    // Too large.
    let huge = vec![b' '; server::github::MAX_BODY + 1];
    let signature = sign(&hook.secret, &huge);
    let headers = [
        json_type,
        event,
        ("x-hub-signature-256", signature.as_str()),
    ];
    let (s, _) = srv.post(&at, &hook.path, &headers, huge).await;
    assert_eq!(s, 413);
    // Signed nonsense is refused without effect.
    let junk = json!({"action": "opened"});
    assert_eq!(srv.deliver(&hook, "pull_request", &junk).await.0, 400);
    let (s, j) = srv.deliver(&hook, "issues", &junk).await;
    assert_eq!((s, j["ignored"].is_string()), (200, true));
    // The same body signed correctly goes through.
    let (s, j) = srv
        .post(&at, &hook.path, &[json_type, event, signed], body)
        .await;
    assert_eq!((s, j["linked"].as_i64()), (200, Some(1)), "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_secret_replaces_the_old_and_disconnecting_ends_the_hook(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    let ping = json!({"zen": "hello"});
    let (s, j) = srv.admin(Method::POST, "/secret", None).await;
    assert_eq!(s, 200, "{j}");
    let new = Hook {
        path: hook.path.clone(),
        secret: text(&j["secret"]),
    };
    assert_ne!(new.secret, hook.secret);
    assert_eq!(srv.deliver(&hook, "ping", &ping).await.0, 401);
    assert_eq!(srv.deliver(&new, "ping", &ping).await.0, 200);
    assert_eq!(srv.admin(Method::DELETE, "", None).await.0, 200);
    assert_eq!(srv.deliver(&new, "ping", &ping).await.0, 404);
    assert_eq!(srv.admin(Method::DELETE, "", None).await.0, 404);
    assert_eq!(srv.admin(Method::POST, "/secret", None).await.0, 404);
    // A new connection is a new address and secret.
    let again = srv.connect().await;
    assert_ne!(again.path, hook.path);
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_a_server_key_nothing_is_offered(pool: PgPool) {
    let srv = start(pool, |c| c.secret_key = None).await;
    let (s, j) = srv.admin(Method::GET, "", None).await;
    assert_eq!((s, &j["configured"]), (200, &J::Bool(false)));
    let (s, j) = srv.admin(Method::POST, "", None).await;
    assert_eq!(s, 409);
    assert!(text(&j["error"]).contains("SECRET_KEY"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_flood_of_deliveries_is_refused(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    let ping = json!({"zen": "hello"});
    let mut answers = vec![];
    for _ in 0..6 {
        let burst = (0..25).map(|_| srv.deliver(&hook, "ping", &ping));
        answers.extend(futures::future::join_all(burst).await);
    }
    assert!(answers.iter().any(|a| a.0 == 200));
    assert!(answers.iter().any(|a| a.0 == 429));
    assert!(answers.iter().all(|a| [200, 429, 503].contains(&a.0)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_webhook_listener_offers_nothing_else(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let body = json!({"email": "mallory@example.com"}).to_string();
    for path in [
        "/auth/dev-login",
        "/me",
        "/healthz",
        "/metrics",
        "/sync/bootstrap",
        "/api/v1/issues",
        "/workspaces",
    ] {
        let headers = [("content-type", "application/json")];
        let (s, _) = srv
            .post(&srv.hooks_base, path, &headers, body.clone().into_bytes())
            .await;
        assert_eq!(s, 404, "{path}");
        let get = srv.http.get(format!("{}{path}", srv.hooks_base));
        assert_eq!(get.send().await.unwrap().status().as_u16(), 404, "{path}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_branch_then_a_pull_request_then_its_merge_move_the_issue(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    let issue = srv.issue(srv.team).await; // ENG-1
    let [_, todo, progress, done] = BACKLOG_TODO_PROGRESS_DONE;
    // Not enabled yet: nothing at all.
    let early = push("ada/eng-1-first", &[('a', "start")]);
    assert_eq!(srv.ok(&hook, "push", &early).await, (0, 0));
    assert_eq!(srv.at(issue).await, todo);
    // A review status after In Progress.
    let review = Uuid::now_v7();
    let progress_row = srv
        .st
        .store
        .get(srv.ws, ModelKind::WorkflowState, Srv::state(srv.team, 2))
        .await
        .unwrap()
        .unwrap();
    let done_row = srv
        .st
        .store
        .get(srv.ws, ModelKind::WorkflowState, Srv::state(srv.team, 3))
        .await
        .unwrap()
        .unwrap();
    let position = fracindex::between(
        Some(progress_row.str("position")),
        Some(done_row.str("position")),
    );
    srv.system(vec![Op::Insert {
        model: ModelKind::WorkflowState,
        id: review,
        fields: WorkflowState {
            id: review,
            team_id: srv.team,
            name: "In Review".into(),
            kind: STATE_STARTED,
            position,
            color: "#30a46c".into(),
        }
        .to_fields(),
    }])
    .await;
    let rule = srv.enable(srv.team, json!({})).await;
    assert_eq!(rule["on_review"], json!(review));
    let branch = push("ada/eng-1-login", &[('b', "work")]);
    assert_eq!(srv.ok(&hook, "push", &branch).await, (1, 1));
    assert_eq!(srv.at(issue).await, progress);
    let links = srv.links(issue).await;
    assert_eq!(links[0].kind, GIT_BRANCH);
    assert_eq!(
        links[0].url,
        "https://github.com/acme/app/tree/ada/eng-1-login"
    );

    let in_review = || async {
        let row = srv.st.store.get(srv.ws, ModelKind::Issue, issue).await;
        row.unwrap().unwrap().id_field("state_id") == Some(review)
    };
    // A draft changes nothing here; ready for review does.
    let draft = pull("opened", 4, "ENG-1: login", "", "draft", 1);
    assert_eq!(srv.ok(&hook, "pull_request", &draft).await, (1, 0));
    let opened = pull("ready_for_review", 4, "ENG-1: login", "", "open", 2);
    assert_eq!(srv.ok(&hook, "pull_request", &opened).await, (0, 1));
    assert!(in_review().await);
    // Back to draft never moves backwards.
    let again = pull("converted_to_draft", 4, "ENG-1: login", "", "draft", 3);
    assert_eq!(srv.ok(&hook, "pull_request", &again).await, (0, 0));
    assert!(in_review().await);
    let merged = pull("closed", 4, "ENG-1: login", "", "merged", 5);
    assert_eq!(srv.ok(&hook, "pull_request", &merged).await, (0, 1));
    assert_eq!(srv.at(issue).await, done);
    let pr = srv
        .links(issue)
        .await
        .into_iter()
        .find(|l| l.kind == GIT_PULL_REQUEST)
        .unwrap();
    assert_eq!((pr.number, pr.state, pr.closing), (4, GIT_MERGED, true));
    assert_eq!(pr.title, "ENG-1: login");
    assert_eq!(pr.url, "https://github.com/acme/app/pull/4");

    // Everything is attributed to GitHub.
    let actor = github_actor_id(srv.ws);
    let history = srv.rows(ModelKind::IssueHistory, issue).await;
    assert!(
        history
            .iter()
            .all(|h| h.id_field("actor_id") == Some(actor))
    );
    let events: Vec<&str> = history
        .iter()
        .filter(|h| h.str("field") == GIT_HISTORY_FIELD)
        .map(|h| h.str("from_value"))
        .collect();
    for e in ["linked", "ready", "draft", "merged"] {
        assert!(events.contains(&e), "{events:?}");
    }
    assert_eq!(
        history
            .iter()
            .filter(|h| h.str("field") == "state_id")
            .count(),
        3
    );

    // Someone reopens the issue; a replayed or late delivery leaves it alone.
    srv.system(vec![Op::Update {
        model: ModelKind::Issue,
        id: issue,
        fields: [("state_id".to_string(), Value::Id(Srv::state(srv.team, 1)))].into(),
    }])
    .await;
    let (s, j) = srv.deliver(&hook, "pull_request", &merged).await;
    assert_eq!((s, &j["duplicate"]), (200, &J::Bool(true)));
    for stale in [
        pull("opened", 4, "ENG-1: login", "", "open", 2),
        pull("reopened", 4, "ENG-1: login!", "", "open", 9),
    ] {
        assert_eq!(srv.ok(&hook, "pull_request", &stale).await, (0, 0));
    }
    // Even after the replay record is gone, the same state moves nothing.
    sqlx::query("DELETE FROM github_deliveries")
        .execute(&srv.st.pg)
        .await
        .unwrap();
    assert_eq!(srv.ok(&hook, "pull_request", &merged).await, (0, 0));
    assert_eq!(srv.ok(&hook, "push", &branch).await, (0, 0));
    assert_eq!(srv.at(issue).await, todo);
}

#[sqlx::test(migrations = "../../migrations")]
async fn teams_without_the_integration_are_never_touched(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    srv.enable(srv.team, json!({})).await;
    let ours = srv.issue(srv.team).await;
    let theirs = srv.issue(srv.ops).await;
    let body = "Fixes ENG-1, OPS-1 and ENG-999";
    let opened = pull("opened", 1, "OPS-1 tidy", body, "open", 1);
    assert_eq!(srv.ok(&hook, "pull_request", &opened).await, (1, 1));
    let commits = push("main", &[('c', "fixes OPS-1")]);
    assert_eq!(srv.ok(&hook, "push", &commits).await, (0, 0));
    let branch = push("ops-1-x", &[]);
    assert_eq!(srv.ok(&hook, "push", &branch).await, (0, 0));
    let merged = pull("closed", 1, "OPS-1 tidy", body, "merged", 2);
    assert_eq!(srv.ok(&hook, "pull_request", &merged).await, (0, 1));
    assert_eq!((srv.at(ours).await, srv.at(theirs).await), (3, 1));
    assert!(srv.links(theirs).await.is_empty());
    assert!(srv.rows(ModelKind::IssueHistory, theirs).await.is_empty());
    // Turned off again: links stay as they were and nothing moves.
    srv.enable(srv.ops, json!({})).await;
    let opened = pull("opened", 2, "OPS-1 more", "", "open", 3);
    assert_eq!(srv.ok(&hook, "pull_request", &opened).await, (1, 1));
    let off = Some(json!({"enabled": false}));
    srv.admin(Method::PUT, &format!("/teams/{}", srv.ops), off)
        .await;
    let merged = pull("closed", 2, "OPS-1 more", "", "merged", 4);
    assert_eq!(srv.ok(&hook, "pull_request", &merged).await, (0, 0));
    assert_eq!(srv.at(theirs).await, 2);
    assert_eq!(srv.links(theirs).await[0].state, GIT_OPEN);
}

#[sqlx::test(migrations = "../../migrations")]
async fn merging_waits_for_the_other_closing_pull_requests(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    srv.enable(srv.team, json!({})).await;
    let issue = srv.issue(srv.team).await;
    let part = srv.issue(srv.team).await; // ENG-2, only referenced
    for n in [1, 2] {
        let p = pull("opened", n, "work", "Fixes ENG-1. Part of ENG-2", "open", 1);
        srv.ok(&hook, "pull_request", &p).await;
    }
    let first = pull(
        "closed",
        1,
        "work",
        "Fixes ENG-1. Part of ENG-2",
        "merged",
        2,
    );
    assert_eq!(srv.ok(&hook, "pull_request", &first).await, (0, 0));
    assert_eq!(srv.at(issue).await, 2);
    // The other one is dropped: what was merged completes the issue.
    let dropped = pull(
        "closed",
        2,
        "work",
        "Fixes ENG-1. Part of ENG-2",
        "closed",
        3,
    );
    assert_eq!(srv.ok(&hook, "pull_request", &dropped).await, (0, 1));
    assert_eq!((srv.at(issue).await, srv.at(part).await), (3, 2));
}

#[sqlx::test(migrations = "../../migrations")]
async fn editing_the_reference_out_removes_the_link(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    srv.enable(srv.team, json!({})).await;
    let first = srv.issue(srv.team).await;
    let second = srv.issue(srv.team).await;
    let opened = pull("opened", 1, "work", "Fixes ENG-1", "open", 1);
    assert_eq!(srv.ok(&hook, "pull_request", &opened).await, (1, 1));
    let edited = pull("edited", 1, "work", "Fixes ENG-2", "open", 2);
    assert_eq!(srv.ok(&hook, "pull_request", &edited).await, (1, 1));
    assert!(srv.links(first).await.is_empty());
    assert_eq!(srv.links(second).await.len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_fork_moves_nothing_until_it_is_merged(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    srv.enable(srv.team, json!({})).await;
    let issue = srv.issue(srv.team).await;
    let fork = |mut p: J| {
        p["pull_request"]["head"]["repo"]["full_name"] = json!("mallory/app");
        p
    };
    let opened = fork(pull("opened", 1, "ENG-1", "", "open", 1));
    assert_eq!(srv.ok(&hook, "pull_request", &opened).await, (1, 0));
    assert_eq!(srv.at(issue).await, 1);
    // Nor does it hold the team's own pull request back.
    let ours = pull("closed", 2, "ENG-1", "", "merged", 2);
    assert_eq!(srv.ok(&hook, "pull_request", &ours).await, (1, 1));
    assert_eq!(srv.at(issue).await, 3);
    let other = srv.issue(srv.team).await; // ENG-2
    let opened = fork(pull("opened", 3, "ENG-2", "", "open", 3));
    srv.ok(&hook, "pull_request", &opened).await;
    let merged = fork(pull("closed", 3, "ENG-2", "", "merged", 4));
    assert_eq!(srv.ok(&hook, "pull_request", &merged).await, (0, 1));
    assert_eq!(srv.at(other).await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn commits_start_an_issue_and_complete_it_on_the_default_branch(pool: PgPool) {
    let srv = start(pool, |_| {}).await;
    let hook = srv.connect().await;
    srv.enable(srv.team, json!({})).await;
    let issue = srv.issue(srv.team).await;
    let quiet = push("topic", &[('a', "mentions ENG-1 in passing")]);
    assert_eq!(srv.ok(&hook, "push", &quiet).await, (0, 0));
    let work = push("topic", &[('b', "fixes ENG-1")]);
    assert_eq!(srv.ok(&hook, "push", &work).await, (1, 1));
    assert_eq!(srv.at(issue).await, 2);
    let landed = push("main", &[('b', "fixes ENG-1")]);
    assert_eq!(srv.ok(&hook, "push", &landed).await, (0, 1));
    assert_eq!(srv.at(issue).await, 3);
    let links = srv.links(issue).await;
    assert_eq!(links.len(), 1);
    assert_eq!((links[0].kind, links[0].state), (GIT_COMMIT, GIT_MERGED));
    assert_eq!(
        links[0].url,
        format!("https://github.com/acme/app/commit/{}", "b".repeat(40))
    );
    // Deliveries racing each other write one link.
    let other = srv.issue(srv.team).await; // ENG-2
    let a = push("one", &[('d', "fixes ENG-2")]);
    let mut b = a.clone();
    b["ref"] = json!("refs/heads/two");
    let both = futures::future::join(srv.ok(&hook, "push", &a), srv.ok(&hook, "push", &b)).await;
    assert_eq!(both.0.0 + both.1.0, 1);
    assert_eq!(srv.links(other).await.len(), 1);
}
