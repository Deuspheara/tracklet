//! A stand-in for GitHub, in memory: enough of the REST API, the sign-in of an app and its
//! webhooks to try the whole connection without an account. Tests change its state and make it
//! misbehave.
//!
//! Owns: `FakeGitHub`, `Pull`, `Delivery`. Parts: `gitlab`, `slack`, `sentry`, `teams` (the same
//! for them).
//! Not allowed: use outside tests and local trials: it accepts what GitHub would not.
mod api;
pub mod gitlab;
pub mod sentry;
pub mod slack;
pub mod teams;
mod time;

use crate::github::{Settings, webhook};
use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{KeyPair, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
pub use time::rfc3339;

const WEBHOOK_SECRET: &str = "fake-webhook-secret";
const CLIENT_ID: &str = "fake-client";
const CLIENT_SECRET: &str = "fake-client-secret";

#[derive(Clone, Debug)]
pub struct Pull {
    pub number: i64,
    pub title: String,
    pub body: String,
    pub branch: String,
    pub draft: bool,
    pub closed: bool,
    pub merged: bool,
    /// Unix seconds.
    pub updated: u64,
}

impl Pull {
    /// An open pull request changed just now.
    pub fn open(number: i64, title: &str, branch: &str) -> Self {
        Pull {
            number,
            title: title.to_string(),
            body: String::new(),
            branch: branch.to_string(),
            draft: false,
            closed: false,
            merged: false,
            updated: time::now(),
        }
    }

    fn json(&self, repo: &str) -> Value {
        let at = rfc3339(self.updated);
        json!({
            "number": self.number,
            "title": self.title,
            "body": self.body,
            "state": if self.closed || self.merged { "closed" } else { "open" },
            "draft": self.draft,
            "merged_at": self.merged.then(|| at.clone()),
            "updated_at": at,
            "head": { "ref": self.branch, "repo": { "full_name": repo } },
        })
    }
}

/// A webhook delivery as GitHub would send it.
pub struct Delivery {
    pub event: &'static str,
    pub body: Vec<u8>,
    pub signature: String,
}

#[derive(Default)]
struct Installation {
    account: String,
    suspended: bool,
    /// Repository name to its pull requests by number.
    repos: BTreeMap<String, BTreeMap<i64, Pull>>,
}

#[derive(Default)]
struct State {
    installations: HashMap<u64, Installation>,
    /// Which installations each person can manage.
    people: HashMap<String, HashSet<u64>>,
    /// Unused sign-in codes to the person they stand for.
    codes: HashMap<String, String>,
    /// Repositories GitHub answers 403 about.
    blocked: HashSet<String>,
    /// Tokens made for installations.
    tokens: HashMap<String, u64>,
    comments: HashMap<(String, i64), Vec<(u64, String)>>,
    /// Requests still to be answered with a rate limit, and the wait they name.
    limited: (u32, u64),
    /// Requests still to be answered with a server error.
    failing: u32,
    /// Accept the next comment, then answer with a server error.
    drop_next_comment: bool,
    /// Every request: method and path.
    calls: Vec<String>,
    next: u64,
}

#[derive(Clone)]
struct Shared {
    state: Arc<Mutex<State>>,
    public_key: Arc<Vec<u8>>,
}

/// A running stand-in.
pub struct FakeGitHub {
    shared: Shared,
    pub url: String,
    private_key: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for FakeGitHub {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl FakeGitHub {
    pub async fn start() -> anyhow::Result<Self> {
        Self::start_on("127.0.0.1:0").await
    }

    pub async fn start_on(address: &str) -> anyhow::Result<Self> {
        let key = RsaKeyPair::generate(KeySize::Rsa2048).map_err(|_| anyhow::anyhow!("no key"))?;
        let der = key.as_der().map_err(|_| anyhow::anyhow!("no key"))?;
        let body = STANDARD.encode(der.as_ref());
        let lines: Vec<&str> = body
            .as_bytes()
            .chunks(64)
            .filter_map(|c| std::str::from_utf8(c).ok())
            .collect();
        let private_key = format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            lines.join("\n")
        );
        let shared = Shared {
            state: Default::default(),
            public_key: Arc::new(key.public_key().as_ref().to_vec()),
        };
        let listener = tokio::net::TcpListener::bind(address).await?;
        let url = format!("http://{}", listener.local_addr()?);
        let app = api::router(shared.clone());
        let server = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!(error = %e, "the fake GitHub stopped");
            }
        });
        Ok(Self {
            shared,
            url,
            private_key,
            server,
        })
    }

    /// The settings of an app registered with this stand-in.
    pub fn settings(&self) -> Settings {
        Settings {
            app_id: "1234".into(),
            slug: "tracklet-test".into(),
            private_key: self.private_key.clone(),
            webhook_secret: WEBHOOK_SECRET.into(),
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            api_url: self.url.clone(),
            web_url: self.url.clone(),
        }
    }

    /// `person` installs the app on `account` with these repositories. Answers the
    /// installation's number.
    pub fn install(&self, person: &str, account: &str, repos: &[&str]) -> u64 {
        let mut state = self.shared.state.lock();
        state.next += 1;
        let id = 1000 + state.next;
        let installation = Installation {
            account: account.to_string(),
            suspended: false,
            repos: repos
                .iter()
                .map(|r| (r.to_string(), BTreeMap::new()))
                .collect(),
        };
        state.installations.insert(id, installation);
        state
            .people
            .entry(person.to_string())
            .or_default()
            .insert(id);
        id
    }

    /// The code GitHub sends back with `person` after they agree.
    pub fn code_for(&self, person: &str) -> String {
        let mut state = self.shared.state.lock();
        state.next += 1;
        let code = format!("code-{}", state.next);
        state.codes.insert(code.clone(), person.to_string());
        code
    }

    /// Create or change a pull request, without telling anyone.
    pub fn put_pull(&self, repo: &str, pull: Pull) {
        let mut state = self.shared.state.lock();
        for installation in state.installations.values_mut() {
            if let Some(pulls) = installation.repos.get_mut(repo) {
                pulls.insert(pull.number, pull.clone());
            }
        }
    }

    /// The delivery that announces the pull request as it is now.
    pub fn pull_delivery(
        &self,
        installation: u64,
        repo: &str,
        number: i64,
        action: &str,
    ) -> Delivery {
        let state = self.shared.state.lock();
        let pull = state
            .installations
            .get(&installation)
            .and_then(|i| i.repos.get(repo))
            .and_then(|p| p.get(&number))
            .map(|p| p.json(repo))
            .unwrap_or_default();
        let body = json!({
            "action": action,
            "pull_request": pull,
            "repository": { "full_name": repo, "default_branch": "main" },
            "installation": { "id": installation },
        });
        delivery("pull_request", body)
    }

    /// The delivery that says the installation was removed, suspended or restored.
    pub fn installation_delivery(&self, installation: u64, action: &str) -> Delivery {
        let body = json!({ "action": action, "installation": { "id": installation } });
        delivery("installation", body)
    }

    /// The app is removed from the account.
    pub fn uninstall(&self, installation: u64) {
        let mut state = self.shared.state.lock();
        state.installations.remove(&installation);
        state.tokens.retain(|_, id| *id != installation);
    }

    pub fn installed(&self, installation: u64) -> bool {
        self.shared
            .state
            .lock()
            .installations
            .contains_key(&installation)
    }

    /// GitHub refuses the pull requests of `repo` from now on, as for a blocked repository.
    pub fn block(&self, repo: &str) {
        self.shared.state.lock().blocked.insert(repo.to_string());
    }

    pub fn suspend(&self, installation: u64, suspended: bool) {
        let mut state = self.shared.state.lock();
        if let Some(i) = state.installations.get_mut(&installation) {
            i.suspended = suspended;
        }
        state.tokens.retain(|_, id| *id != installation);
    }

    /// Answer the next `requests` with a rate limit naming `seconds`.
    pub fn limit(&self, requests: u32, seconds: u64) {
        self.shared.state.lock().limited = (requests, seconds);
    }

    /// Answer the next `requests` with a server error.
    pub fn fail(&self, requests: u32) {
        self.shared.state.lock().failing = requests;
    }

    /// Keep the next comment, but answer as if something broke: a crash between a call and its
    /// record.
    pub fn drop_next_comment_answer(&self) {
        self.shared.state.lock().drop_next_comment = true;
    }

    pub fn comments(&self, repo: &str, number: i64) -> Vec<String> {
        let state = self.shared.state.lock();
        state
            .comments
            .get(&(repo.to_string(), number))
            .map(|c| c.iter().map(|(_, body)| body.clone()).collect())
            .unwrap_or_default()
    }

    /// Requests made so far, as `METHOD /path`.
    pub fn calls(&self) -> Vec<String> {
        self.shared.state.lock().calls.clone()
    }

    pub fn forget_calls(&self) {
        self.shared.state.lock().calls.clear();
    }
}

fn delivery(event: &'static str, body: Value) -> Delivery {
    let body = body.to_string().into_bytes();
    let signature = webhook::sign(WEBHOOK_SECRET, &body);
    Delivery {
        event,
        body,
        signature,
    }
}
