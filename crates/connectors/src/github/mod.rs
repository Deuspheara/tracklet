//! A GitHub App, called directly: the app signs in with its key, makes short-lived tokens for an
//! installation (kept in memory, never stored), reads pull requests with conditional requests,
//! writes comments, and checks the app's webhooks.
//!
//! Owns: `GitHubApp`, `Settings`. Parts: `auth` (keys and tokens), `http` (one request and what
//! its answer means), `pulls` (reading), `webhook` (deliveries), `write` (comments).
//! Not allowed: logging a token, a key or a secret.
mod auth;
mod http;
mod pulls;
pub mod webhook;
mod write;

use crate::*;
use async_trait::async_trait;
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

/// Most pages read for one list: 100 repositories a page, 50 pull requests a page.
pub(crate) const MAX_PAGES: usize = 20;

/// The app's own settings, from the server's environment.
#[derive(Clone)]
pub struct Settings {
    pub app_id: String,
    /// The app's name in addresses: `github.com/apps/<slug>`.
    pub slug: String,
    /// The private key file GitHub gave, as PEM.
    pub private_key: String,
    pub webhook_secret: String,
    pub client_id: String,
    pub client_secret: String,
    /// `https://api.github.com`, or a stand-in.
    pub api_url: String,
    /// `https://github.com`, or a stand-in.
    pub web_url: String,
}

impl std::fmt::Debug for Settings {
    /// Without the key and the secrets.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("app_id", &self.app_id)
            .field("slug", &self.slug)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

pub struct GitHubApp {
    pub(crate) settings: Settings,
    pub(crate) key: auth::AppKey,
    pub(crate) client: reqwest::Client,
    /// Installation tokens by installation, with when to stop using them.
    pub(crate) tokens: Mutex<HashMap<String, auth::Token>>,
}

impl GitHubApp {
    /// Fails when the private key cannot be read.
    pub fn new(mut settings: Settings) -> anyhow::Result<Self> {
        for url in [&mut settings.api_url, &mut settings.web_url] {
            *url = url.trim_end_matches('/').to_string();
        }
        let key = auth::AppKey::read(&settings.private_key)?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::limited(3))
            .user_agent("Tracklet")
            .build()?;
        Ok(Self {
            settings,
            key,
            client,
            tokens: Default::default(),
        })
    }
}

#[async_trait]
impl Connect for GitHubApp {
    fn begin_connect(&self, state: &str, _verifier: &str) -> Result<String> {
        let base = format!(
            "{}/apps/{}/installations/new",
            self.settings.web_url, self.settings.slug
        );
        let url = url::Url::parse_with_params(&base, [("state", state)])
            .map_err(|e| ConnectorError::Invalid(format!("the app's address: {e}")))?;
        Ok(url.into())
    }

    /// GitHub names the installation, and says when an organization's owner must approve first.
    fn read_return(&self, query: &BTreeMap<String, String>) -> Returned {
        let get = |k: &str| query.get(k).cloned().unwrap_or_default();
        if get("setup_action") == "request" {
            return Returned::Waiting(
                "GitHub asked the organization's owner to approve: connect again afterwards".into(),
            );
        }
        Returned::Back(ConnectReturn {
            code: get("code"),
            claimed_id: get("installation_id"),
            ..Default::default()
        })
    }

    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected> {
        self.confirm_installation(back).await
    }

    async fn disconnect(&self, c: &ConnectionRef) -> Result<()> {
        self.uninstall(c).await
    }
}

#[async_trait]
impl SyncSource for GitHubApp {
    async fn streams(&self, c: &ConnectionRef) -> Result<Vec<Stream>> {
        self.repositories(c).await
    }

    async fn check(&self, c: &ConnectionRef, stream: &Stream, at: &Cursor) -> Result<Check> {
        self.check_pulls(c, stream, at).await
    }

    async fn changes(&self, c: &ConnectionRef, stream: &Stream, at: &Cursor) -> Result<Page> {
        self.changed_pulls(c, stream, at).await
    }

    async fn item(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        number: i64,
    ) -> Result<serde_json::Value> {
        self.pull(c, stream, number).await
    }
}

#[async_trait]
impl Write for GitHubApp {
    async fn write(&self, c: &ConnectionRef, op: &ProviderOp, key: &EffectKey) -> Result<Receipt> {
        self.write_once(c, op, key).await
    }
}

impl Webhook for GitHubApp {
    fn signature_header(&self) -> &'static str {
        "x-hub-signature-256"
    }

    fn kind_header(&self) -> &'static str {
        "x-github-event"
    }

    fn verify_webhook(&self, kind: &str, signature: &str, body: &[u8]) -> Result<ConnectorEvent> {
        webhook::verify(&self.settings.webhook_secret, kind, signature, body)
    }

    fn meaning(&self, event: &ConnectorEvent) -> Meaning {
        webhook::meaning(event)
    }
}

/// The app, registered with every ability.
pub fn registered(app: GitHubApp) -> Registered {
    Registered::full(description(), std::sync::Arc::new(app))
}

/// What GitHub is, for the screens and the server.
pub fn description() -> Description {
    Description {
        id: Provider::Github,
        name: "GitHub",
        summary: "Pull requests, branches and commits link to the issues they name and move them.",
        sign_in: SignIn::AppInstall,
        abilities: vec![],
        events: webhook::STORED.to_vec(),
        resources: Some(Resources {
            one: "repository",
            many: "repositories",
            url: Some("https://github.com/{}"),
            per_team: true,
            default_all: true,
        }),
        settings: vec![
            "GITHUB_APP_ID",
            "GITHUB_APP_SLUG",
            "GITHUB_APP_PRIVATE_KEY",
            "GITHUB_APP_WEBHOOK_SECRET",
            "GITHUB_APP_CLIENT_ID",
            "GITHUB_APP_CLIENT_SECRET",
        ],
        link_hosts: vec!["github.com"],
        page: Some("github"),
        webhook_path: Some("/webhooks/github-app"),
        personal_grant: false,
    }
}
