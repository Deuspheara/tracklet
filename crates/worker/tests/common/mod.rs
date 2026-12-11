//! What the end-to-end tests share: a server, a stand-in GitHub, a Temporal and workers as
//! processes. Each test binary uses its own part of it.
#![allow(dead_code)]

use connectors::fake::FakeGitHub;
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::{Config, ModelConfig, TemporalConfig};
use server::{AppState, router, state_from_pool};
use sqlx::PgPool;
use std::net::SocketAddr;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sync_server::Store;
use uuid::Uuid;

pub const REPO: &str = "acme/app";
pub fn temporal_address() -> String {
    std::env::var("TEMPORAL_ADDRESS").unwrap_or_else(|_| "127.0.0.1:7233".into())
}

pub fn ago(seconds: u64) -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - seconds
}

pub struct Rig {
    pub st: AppState,
    pub base: String,
    pub fake: FakeGitHub,
    pub http: reqwest::Client,
    pub owner: String,
    pub ws: Uuid,
    pub team: Uuid,
    pub issues: Vec<Uuid>,
    pub queue: String,
    /// The environment a worker needs.
    env: Vec<(String, String)>,
    workers: Vec<Child>,
    dispatcher: tokio::task::JoinHandle<()>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.dispatcher.abort();
        for worker in &mut self.workers {
            let _ = worker.kill();
            let _ = worker.wait();
        }
    }
}

/// A server with `issues` issues, its signals dispatched, and one worker.
pub async fn rig(pool: PgPool, floor_secs: u64, issues: usize) -> Rig {
    rig_with(pool, floor_secs, issues, None).await
}

/// `model`: the address of a stand-in for the model API, for agent runs.
pub async fn rig_with(pool: PgPool, floor_secs: u64, issues: usize, model: Option<String>) -> Rig {
    let fake = FakeGitHub::start().await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let queue = format!("test-{}", Uuid::new_v4().simple());
    let mut cfg = Config::from_vars(|_| None);
    cfg.dev_auth = true;
    cfg.public_url = base.clone();
    cfg.rate_limit_per_sec = 10_000.0;
    cfg.github_app = Some(fake.settings());
    cfg.temporal = Some(TemporalConfig {
        address: temporal_address(),
        namespace: "tracklet".into(),
        task_queue: queue.clone(),
    });
    cfg.model = model.clone().map(|api_url| ModelConfig {
        api_key: "test-key".into(),
        api_url,
        model: "claude-opus-5-5".into(),
    });
    let st = state_from_pool(cfg, pool.clone(), Arc::new(bus::MemoryBus::new()), None).unwrap();
    let app = router(st.clone()).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let dispatching = st.clone();
    let dispatcher = tokio::spawn(async move {
        loop {
            if let Err(e) = server::integrations::outbox::dispatch(&dispatching).await {
                eprintln!("dispatch: {e:#}");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    let mut database: url::Url = std::env::var("DATABASE_URL").unwrap().parse().unwrap();
    database.set_path(pool.connect_options().get_database().unwrap());
    let settings = fake.settings();
    use base64::Engine as _;
    let key = base64::engine::general_purpose::STANDARD.encode(&settings.private_key);
    let env = [
        ("DATABASE_URL", database.to_string()),
        ("PUBLIC_URL", base.clone()),
        // The test server is plain http on localhost.
        ("DEV_AUTH", "1".into()),
        ("TEMPORAL_ADDRESS", temporal_address()),
        ("TEMPORAL_NAMESPACE", "tracklet".into()),
        ("TEMPORAL_TASK_QUEUE", queue.clone()),
        ("SYNC_FLOOR_SECS", floor_secs.to_string()),
        // A killed worker's activity goes to the next one in seconds, not after 30.
        ("ACTIVITY_HEARTBEAT_SECS", "3".into()),
        ("GITHUB_APP_ID", settings.app_id),
        ("GITHUB_APP_SLUG", settings.slug),
        ("GITHUB_APP_PRIVATE_KEY", key),
        ("GITHUB_APP_WEBHOOK_SECRET", settings.webhook_secret),
        ("GITHUB_APP_CLIENT_ID", settings.client_id),
        ("GITHUB_APP_CLIENT_SECRET", settings.client_secret),
        ("GITHUB_API_URL", settings.api_url),
        ("GITHUB_WEB_URL", settings.web_url),
        ("RUST_LOG", "warn".into()),
    ]
    .map(|(k, v)| (k.to_string(), v))
    .into_iter()
    .chain(model.into_iter().flat_map(|url| {
        [
            ("ANTHROPIC_API_KEY".to_string(), "test-key".to_string()),
            ("ANTHROPIC_API_URL".to_string(), url),
        ]
    }))
    .collect();
    let mut rig = Rig {
        st,
        base,
        fake,
        http: reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap(),
        owner: String::new(),
        ws: Uuid::nil(),
        team: Uuid::nil(),
        issues: vec![],
        queue,
        env,
        workers: vec![],
        dispatcher,
    };
    let login = rig
        .call(
            Method::POST,
            "/auth/dev-login",
            json!({"email": "ada@example.test"}),
        )
        .await;
    rig.owner = login["session_token"].as_str().unwrap().to_string();
    let ws = rig
        .call(
            Method::POST,
            "/workspaces",
            json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"}),
        )
        .await;
    rig.ws = ws["id"].as_str().unwrap().parse().unwrap();
    rig.team = ws["team_id"].as_str().unwrap().parse().unwrap();
    for n in 1..=issues {
        let body = json!({"workspace": rig.ws, "team": "ENG", "title": format!("Issue {n}")});
        let issue = rig.call(Method::POST, "/api/v1/issues", body).await;
        let id = issue["id"]
            .as_str()
            .or_else(|| issue["issue"]["id"].as_str());
        rig.issues
            .push(id.unwrap_or_else(|| panic!("{issue}")).parse().unwrap());
    }
    rig.start_worker();
    rig
}

impl Rig {
    pub fn start_worker(&mut self) {
        let worker = Command::new(env!("CARGO_BIN_EXE_worker"))
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        self.workers.push(worker);
    }

    pub fn kill_worker(&mut self) {
        if let Some(mut worker) = self.workers.pop() {
            worker.kill().unwrap();
            worker.wait().unwrap();
        }
    }

    pub async fn call(&self, method: Method, path: &str, body: J) -> J {
        let mut request = self
            .http
            .request(method.clone(), format!("{}{path}", self.base));
        if !self.owner.is_empty() {
            request = request.bearer_auth(&self.owner);
        }
        if !body.is_null() {
            request = request.json(&body);
        }
        let answer = request.send().await.unwrap();
        let status = answer.status();
        let body = answer.json().await.unwrap_or(J::Null);
        assert!(status.is_success(), "{method} {path}: {status} {body}");
        body
    }

    pub async fn status(&self) -> J {
        let path = format!("/workspaces/{}/integrations/github", self.ws);
        self.call(Method::GET, &path, J::Null).await
    }

    pub async fn connection(&self) -> J {
        self.status().await["connections"][0].clone()
    }

    /// Install the app, go through the connect flow and enable the team.
    pub async fn connect(&self) -> u64 {
        let installation = self.fake.install("ada", "acme", &[REPO]);
        self.finish_connect(installation).await;
        installation
    }

    pub async fn finish_connect(&self, installation: u64) {
        let path = format!("/workspaces/{}/integrations/github/connect", self.ws);
        let begun = self.call(Method::POST, &path, J::Null).await;
        let url = url::Url::parse(begun["url"].as_str().unwrap()).unwrap();
        let state = url.query_pairs().find(|(k, _)| k == "state").unwrap().1;
        let back = self
            .http
            .get(format!(
                "{}/api/web/integrations/github/callback",
                self.base
            ))
            .query(&[
                ("state", state.as_ref()),
                ("code", &self.fake.code_for("ada")),
                ("installation_id", &installation.to_string()),
            ])
            .header("cookie", format!("tl_session={}", self.owner))
            .send()
            .await
            .unwrap();
        assert_eq!(back.status(), 303);
        let path = format!("/workspaces/{}/github/teams/{}", self.ws, self.team);
        self.call(Method::PUT, &path, json!({"enabled": true}))
            .await;
    }

    pub async fn deliver(&self, delivery: &connectors::fake::Delivery) -> (u16, J) {
        let answer = self
            .http
            .post(format!("{}/webhooks/github-app", self.base))
            .header("content-type", "application/json")
            .header("x-github-event", delivery.event)
            .header("x-hub-signature-256", &delivery.signature)
            .body(delivery.body.clone())
            .send()
            .await
            .unwrap();
        (
            answer.status().as_u16(),
            answer.json().await.unwrap_or(J::Null),
        )
    }

    pub async fn rows(&self, model: ModelKind, field: &str, of: Uuid) -> Vec<Row> {
        self.st
            .store
            .by_index(self.ws, model, field, of)
            .await
            .unwrap()
    }

    /// The states of the links on issue number `n`.
    pub async fn links(&self, n: usize) -> Vec<i64> {
        let found = self
            .rows(ModelKind::GitLink, "issue_id", self.issues[n - 1])
            .await;
        found.iter().map(|l| l.int("state")).collect()
    }

    /// The kind of the status issue number `n` is in.
    pub async fn status_kind(&self, n: usize) -> i64 {
        let store = &self.st.store;
        let issue = store
            .get(self.ws, ModelKind::Issue, self.issues[n - 1])
            .await
            .unwrap()
            .unwrap();
        let state = issue.id_field("state_id").unwrap();
        store
            .get(self.ws, ModelKind::WorkflowState, state)
            .await
            .unwrap()
            .unwrap()
            .int("kind")
    }

    pub async fn history_events(&self, n: usize, event: &str) -> usize {
        self.rows(ModelKind::IssueHistory, "issue_id", self.issues[n - 1])
            .await
            .iter()
            .filter(|h| h.str("field") == GIT_HISTORY_FIELD && h.str("from_value") == event)
            .count()
    }

    /// Wait until the connection has been read at least once.
    pub async fn synced(&self) -> J {
        for _ in 0..300 {
            let c = self.connection().await;
            if c["synced_at"].is_i64()
                && c["repositories"].as_array().is_some_and(|r| !r.is_empty())
            {
                return c;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("never synced: {}", self.status().await);
    }
}

/// Wait up to half a minute (or `$tenths` of a second) for `$ready` to be true.
macro_rules! eventually {
    ($what:literal, $ready:expr) => {
        eventually!($what, $ready, 300)
    };
    ($what:literal, $ready:expr, $tenths:literal) => {{
        let mut ok = false;
        for _ in 0..$tenths {
            if $ready {
                ok = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(ok, "never: {}", $what);
    }};
}
