//! GitLab over OAuth (ADR 0031): a person signs in, the tokens GitLab hands over are kept in the
//! server's vault (reached through `TokenStore`), merge requests are read per project, and each
//! project gets one Tracklet hook per connection whose deliveries are signed with secrets derived
//! for that connection and project.
//!
//! Owns: `GitLab`, `Settings`, `description`, `registered`. Parts: `http` (one request, tokens
//! refreshed through the vault), `auth` (sign-in, refresh, revoke), `projects` (reading), `hooks`
//! (adding, repairing and checking webhooks).
//! Not allowed: storing a token (the vault does), logging a token or an answer's body, or sending
//! a token anywhere but `Settings::url`.
mod auth;
mod hooks;
pub(crate) mod http;
mod projects;

pub use hooks::{hook_token, signing_key};

use crate::*;
use async_trait::async_trait;
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// Most pages read for one list: 100 projects a page, 50 merge requests a page.
pub(crate) const MAX_PAGES: usize = 20;

/// The server's GitLab application and addresses, from its environment.
#[derive(Clone)]
pub struct Settings {
    /// The GitLab instance: `https://gitlab.com`, a self-managed one, or a stand-in.
    pub url: String,
    /// The instance personal access tokens are for, when it is not `url` (a corporate GitLab
    /// read with tokens while OAuth stays on gitlab.com). `None`: `url`.
    pub token_url: Option<String>,
    pub client_id: String,
    pub client_secret: Secret,
    /// Where GitLab sends the browser back: the server's callback for `gitlab`.
    pub callback: String,
    /// Where hooks deliver: the server's `/webhooks/connectors/gitlab`.
    pub hook_url: String,
    /// The key hook secrets are derived from (the server's `SECRET_KEY`).
    pub hook_key: Secret,
    /// Take deliveries without a signature (a self-managed GitLab older than 19).
    pub unsigned_hooks: bool,
}

impl std::fmt::Debug for Settings {
    /// Without the secrets.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("url", &self.url)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

pub struct GitLab {
    pub(crate) settings: Settings,
    /// The instance's host (and port), in connection ids: `gitlab.com:42`.
    pub(crate) host: String,
    /// The instance tokens are for (`Settings::token_url`, else `url`), and its host.
    pub(crate) token_base: String,
    pub(crate) token_host: String,
    pub(crate) client: reqwest::Client,
    pub(crate) vault: Arc<dyn TokenStore>,
    /// Project ids by connection and lower-case path, as last listed.
    pub(crate) ids: Mutex<HashMap<(String, String), u64>>,
}

impl GitLab {
    /// Fails when the instance's address is not an `http(s)` address with a host.
    pub fn new(mut settings: Settings, vault: Arc<dyn TokenStore>) -> anyhow::Result<Self> {
        let (url, host) = instance(&settings.url, "GITLAB_URL")?;
        settings.url = url;
        let (token_base, token_host) = match &settings.token_url {
            Some(t) => instance(t, "GITLAB_TOKEN_URL")?,
            None => (settings.url.clone(), host.clone()),
        };
        // No redirect: a token is never sent anywhere but the instance.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Tracklet")
            .build()?;
        Ok(Self {
            settings,
            host,
            token_base,
            token_host,
            client,
            vault,
            ids: Default::default(),
        })
    }

    /// The address of the instance `c` was made on: its id starts with the host.
    pub(crate) fn base_of(&self, c: &ConnectionRef) -> &str {
        let host = c.external_id.rsplit_once(':').map_or("", |(h, _)| h);
        if host == self.token_host {
            &self.token_base
        } else {
            &self.settings.url
        }
    }

    /// Tracklet's id of `c`: hooks and the vault need it.
    pub(crate) fn local_of<'a>(&self, c: &'a ConnectionRef) -> Result<&'a str> {
        c.local_id
            .as_deref()
            .filter(|l| hooks::is_uuid(l))
            .ok_or_else(|| ConnectorError::Invalid("the connection has no Tracklet id".into()))
    }
}

#[async_trait]
impl Connect for GitLab {
    fn begin_connect(&self, state: &str, verifier: &str) -> Result<String> {
        auth::authorize_url(&self.settings, state, verifier)
    }

    /// GitLab sends `code` and `state`, or `error` when the person declined.
    fn read_return(&self, query: &BTreeMap<String, String>) -> Returned {
        if query.contains_key("error") {
            return Returned::Waiting("GitLab did not give access: connect again to retry".into());
        }
        Returned::Back(ConnectReturn {
            code: query.get("code").cloned().unwrap_or_default(),
            ..Default::default()
        })
    }

    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected> {
        self.sign_in(back).await
    }

    /// Best effort: hooks removed and tokens revoked where GitLab answers. Hooks left behind
    /// cannot verify once the connection is gone, so a failure does not keep it.
    async fn release_tokens(&self, tokens: &Tokens) -> Result<()> {
        self.revoke_tokens(tokens).await
    }

    async fn disconnect(&self, c: &ConnectionRef) -> Result<()> {
        if let Err(e) = self.unwatch_all(c).await {
            tracing::warn!(error = %e, "GitLab hooks could not all be removed");
        }
        if let Err(e) = self.revoke(c).await {
            tracing::warn!(error = %e, "GitLab tokens could not be revoked");
        }
        Ok(())
    }
}

#[async_trait]
impl SyncSource for GitLab {
    async fn streams(&self, c: &ConnectionRef) -> Result<Vec<Stream>> {
        self.projects(c).await
    }

    async fn check(&self, c: &ConnectionRef, stream: &Stream, at: &Cursor) -> Result<Check> {
        self.check_merge_requests(c, stream, at).await
    }

    async fn changes(&self, c: &ConnectionRef, stream: &Stream, at: &Cursor) -> Result<Page> {
        self.changed_merge_requests(c, stream, at).await
    }

    async fn item(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        number: i64,
    ) -> Result<serde_json::Value> {
        self.merge_request(c, stream, number).await
    }

    async fn watch(&self, c: &ConnectionRef, streams: &[Stream]) -> Result<()> {
        self.watch_projects(c, streams).await
    }

    async fn polled(&self, c: &ConnectionRef) -> bool {
        self.personal(c).await.unwrap_or(false)
    }
}

impl Webhook for GitLab {
    fn signature_header(&self) -> &'static str {
        "x-gitlab-token"
    }

    fn kind_header(&self) -> &'static str {
        "x-gitlab-event"
    }

    /// Not used: GitLab's check needs several headers (`verify_delivery`).
    fn verify_webhook(&self, _: &str, _: &str, _: &[u8]) -> Result<ConnectorEvent> {
        Err(ConnectorError::Refused(
            "GitLab deliveries are checked by their headers".into(),
        ))
    }

    fn verify_delivery(
        &self,
        header: &dyn Fn(&str) -> Option<String>,
        body: &[u8],
    ) -> Result<ConnectorEvent> {
        hooks::verify(&self.settings, header, body, hooks::now_secs())
    }

    fn precheck(&self, header: &dyn Fn(&str) -> Option<String>) -> Result<()> {
        hooks::precheck(&self.settings, header)
    }

    fn meaning(&self, event: &ConnectorEvent) -> Meaning {
        match event.kind.as_str() {
            "merge_request" | "push" => Meaning::Store,
            _ => Meaning::Ignore,
        }
    }

    fn shared_senders(&self) -> bool {
        true
    }
}

/// An instance's address without a trailing `/`, and its host (and port).
fn instance(url: &str, name: &str) -> anyhow::Result<(String, String)> {
    let url = url.trim_end_matches('/').to_string();
    let parsed = url::Url::parse(&url)?;
    anyhow::ensure!(
        matches!(parsed.scheme(), "https" | "http") && parsed.path() == "/",
        "{name} must be the instance's address, such as https://gitlab.com"
    );
    let host = match (parsed.host_str(), parsed.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        (None, _) => anyhow::bail!("{name} has no host"),
    };
    Ok((url, host))
}

impl GitLab {
    /// Where a project is seen, `{}` standing for its path.
    fn project_url(&self) -> String {
        format!("{}/{{}}", self.settings.url)
    }
}

#[async_trait]
impl TokenConnect for GitLab {
    async fn connect_with_token(&self, token: &str) -> Result<Connected> {
        self.token_sign_in(token).await
    }
}

/// The connector, registered with what it has: reading, connecting with a read-only token, and,
/// when the server has a GitLab application (`Settings::client_id`), signing in and webhooks.
pub fn registered(gitlab: GitLab) -> Registered {
    let url: &'static str = Box::leak(gitlab.project_url().into_boxed_str());
    let host: &'static str = Box::leak(gitlab.host.clone().into_boxed_str());
    let mut d = description();
    if let Some(r) = d.resources.as_mut() {
        r.url = Some(url);
    }
    d.link_hosts = vec![host];
    if gitlab.token_host != gitlab.host {
        let token_host: &'static str = Box::leak(gitlab.token_host.clone().into_boxed_str());
        d.link_hosts.push(token_host);
    }
    let oauth = !gitlab.settings.client_id.is_empty();
    let me = Arc::new(gitlab);
    let mut r = Registered::bare(d);
    r.sync = Some(me.clone());
    r.token = Some(me.clone());
    if oauth {
        r.connect = Some(me.clone());
        r.webhook = Some(me);
    }
    r
}

/// What GitLab is, for the screens and the server.
pub fn description() -> Description {
    Description {
        id: Provider::Gitlab,
        name: "GitLab",
        summary: "Merge requests, branches and commits link to the issues they name and move them. \
                  Connecting uses your GitLab access to read merge requests and pushes and to add \
                  Tracklet's webhooks to your projects.",
        sign_in: SignIn::Oauth,
        abilities: vec![],
        events: vec!["merge_request", "push"],
        resources: Some(Resources {
            one: "project",
            many: "projects",
            url: Some("https://gitlab.com/{}"),
            per_team: true,
            default_all: true,
        }),
        settings: vec![
            "GITLAB_CLIENT_ID",
            "GITLAB_CLIENT_SECRET",
            "TOKEN_VAULT_KEYS_FILE",
        ],
        link_hosts: vec!["gitlab.com"],
        page: None,
        webhook_path: Some("/webhooks/connectors/gitlab"),
        personal_grant: true,
    }
}
