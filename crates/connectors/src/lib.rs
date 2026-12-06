//! What workflows and the server need from an outside product, whoever does the work: sign-in,
//! asking what changed, reading it, writing, and checking its webhooks
//! (the integrations design, ADR 0030).
//!
//! Owns: the abilities (`Connect`, `SyncSource`, `Webhook`, `Write`; `ConnectorGateway` is all four),
//! the types they speak in, `ConnectorError`.
//! Parts: `describe` (what a connector is, for screens), `registry` (a connector and its
//! abilities), `tokens` (`Secret`, `Tokens` and the vault's interface, ADR 0031), `github` (a
//! GitHub App called directly), `gitlab` (GitLab over OAuth), `slack` and `sentry` (ADR 0032),
//! `teams` (ADR 0035), `standin` (a connector with no outside service), `fake` (stand-ins for
//! GitHub, GitLab, Slack, Sentry and Teams, for tests).
//! Not allowed: product rules (what a pull request means for an issue), storage, workflows.
pub mod describe;
#[cfg(feature = "fake")]
pub mod fake;
pub mod github;
pub mod gitlab;
mod registry;
pub mod sentry;
pub mod slack;
pub mod standin;
pub mod teams;
pub mod tokens;

pub use describe::{Ability, Description, Resources, SignIn};
pub use registry::Registered;
pub use tokens::{Held, Refresh, Secret, TokenStore, Tokens};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::time::Duration;

/// Which connector: its id, as stored in `connections.provider` and used in addresses.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Provider(pub Cow<'static, str>);

#[allow(non_upper_case_globals)]
impl Provider {
    pub const Github: Provider = Provider(Cow::Borrowed("github"));
    pub const StandIn: Provider = Provider(Cow::Borrowed("standin"));
    pub const Gitlab: Provider = Provider(Cow::Borrowed("gitlab"));
    pub const Slack: Provider = Provider(Cow::Borrowed("slack"));
    pub const Sentry: Provider = Provider(Cow::Borrowed("sentry"));
    pub const Teams: Provider = Provider(Cow::Borrowed("teams"));

    pub fn new(id: impl Into<String>) -> Self {
        Provider(Cow::Owned(id.into()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One connected account of a provider: for GitHub, an installation of the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionRef {
    pub provider: Provider,
    pub external_id: String,
    /// Tracklet's id of the connection, when it has one: what the vault keys tokens by and what a
    /// connector's webhooks name (new at every connect).
    #[serde(default)]
    pub local_id: Option<String>,
    /// The account's name at the provider, as kept with the connection, for connectors whose API
    /// is reached per account (Sentry's organisation, and its data region: ADR 0032).
    #[serde(default)]
    pub account: Option<String>,
}

impl ConnectionRef {
    pub fn new(provider: Provider, external_id: impl Into<String>) -> Self {
        Self {
            provider,
            external_id: external_id.into(),
            local_id: None,
            account: None,
        }
    }

    /// The same, with Tracklet's id of it.
    pub fn local(mut self, id: impl ToString) -> Self {
        self.local_id = Some(id.to_string());
        self
    }

    /// The same, with the account's name at the provider.
    pub fn account(mut self, name: impl Into<String>) -> Self {
        self.account = Some(name.into());
        self
    }
}

/// What came back from the provider after the person agreed. Nothing in it is trusted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectReturn {
    /// Proves who agreed; exchanged once.
    pub code: String,
    /// What the browser says was installed. GitHub warns that it can be forged.
    pub claimed_id: String,
    /// The PKCE verifier the server kept for this flow (not from the browser).
    pub verifier: String,
}

/// A connection the provider confirmed to belong to whoever agreed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connected {
    pub connection: ConnectionRef,
    /// The account's name at the provider, to show.
    pub account: String,
    /// What the provider handed over, for the vault; none for connectors that keep no token.
    pub tokens: Option<Tokens>,
}

/// One list of things that change, such as a repository's pull requests.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Stream(pub String);

/// How far a stream has been read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// The provider's time of the newest item read; `None` before the first read.
    pub since: Option<String>,
    /// The tag the provider gave the answer to the last cheap question.
    pub tag: Option<String>,
}

/// The answer to "is anything newer than this?".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub changed: bool,
    /// To keep for the next question.
    pub tag: Option<String>,
}

/// Some of what is newer than a cursor, oldest first.
#[derive(Clone, Debug)]
pub struct Page {
    /// The provider's own objects: whoever applies them reads them as untrusted input.
    pub items: Vec<serde_json::Value>,
    /// Where to go on from once these are applied.
    pub next: Cursor,
    /// More had changed than one read takes: the oldest of it was left out.
    pub truncated: bool,
}

/// Something to do at the provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ProviderOp {
    /// A comment on a pull request or issue.
    Comment {
        repo: String,
        number: i64,
        body: String,
    },
}

/// Names one write, so that it can be found at the provider after a crash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectKey(pub String);

/// What a write made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub id: String,
    pub url: String,
}

/// A delivery whose signature was right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorEvent {
    /// The kind of event, as the provider names it.
    pub kind: String,
    /// What happened to it, where the provider says.
    pub action: Option<String>,
    /// The connection it concerns (none for a delivery about the app itself).
    pub external_id: Option<String>,
    /// Tracklet's id of the connection, when the delivery's secret names it (GitLab's hooks).
    pub local_id: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectorError {
    /// The authorization is gone: someone must connect again.
    #[error("the connection was revoked or suspended")]
    Revoked,
    #[error("rate limited: wait {}s", .0.as_secs())]
    RateLimited(Duration),
    #[error("not found at the provider")]
    NotFound,
    /// The request or the answer is wrong; trying again will not help.
    #[error("{0}")]
    Invalid(String),
    /// Something that was claimed is not so: a signature, an installation, a code.
    #[error("{0}")]
    Refused(String),
    /// The provider or the way to it failed; worth another try.
    #[error("{0}")]
    Unavailable(String),
}

pub type Result<T> = std::result::Result<T, ConnectorError>;

/// What the browser brought back, read by the connector that sent it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Returned {
    /// Something to check with the provider.
    Back(ConnectReturn),
    /// Nothing to check yet: someone else must agree first. Says what to tell the person.
    Waiting(String),
}

/// What a verified delivery asks of its connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// Keep it, to be applied.
    Store,
    /// The provider withdrew or suspended the connection.
    Revoke,
    /// The provider gave it back.
    Restore,
    /// Nothing that is used.
    Ignore,
}

/// Connecting with a token a person made at the provider and handed over, instead of signing
/// in through an application registered there (GitLab's read-only personal access tokens).
#[async_trait]
pub trait TokenConnect: Send + Sync {
    /// The account `token` acts as, checked with the provider, and the token for the vault.
    /// `Refused` when the provider does not accept it or it may do more than read.
    async fn connect_with_token(&self, token: &str) -> Result<Connected>;
}

/// Sign-in: sending the person to the provider and checking what comes back.
#[async_trait]
pub trait Connect: Send + Sync {
    /// Where to send the person; `state` comes back with them. `verifier` is the flow's PKCE
    /// verifier, kept by the server: a connector that uses PKCE sends its challenge.
    fn begin_connect(&self, state: &str, verifier: &str) -> Result<String>;
    /// The query the provider sent the browser back with. `state` is read by the server.
    /// Everything in it is a claim: `finish_connect` must confirm the code and the id with the
    /// provider before anything is kept (the default takes `code` and `id` as they came).
    fn read_return(&self, query: &BTreeMap<String, String>) -> Returned {
        let get = |k: &str| query.get(k).cloned().unwrap_or_default();
        Returned::Back(ConnectReturn {
            code: get("code"),
            claimed_id: get("id"),
            ..Default::default()
        })
    }
    /// What came back, checked with the provider: nothing from the browser is taken on trust.
    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected>;
    async fn disconnect(&self, c: &ConnectionRef) -> Result<()>;
    /// Told once the connection is kept (its tokens in the vault): Sentry's install is verified
    /// only then. A failure leaves the connection kept.
    async fn confirm(&self, _c: &ConnectionRef) -> Result<()> {
        Ok(())
    }
    /// Give back tokens that will not be kept: the sign-in was refused after the provider
    /// answered, or a reconnect replaced them. Best effort.
    async fn release_tokens(&self, _tokens: &Tokens) -> Result<()> {
        Ok(())
    }
}

/// Reading what changed.
#[async_trait]
pub trait SyncSource: Send + Sync {
    /// The streams this connection can read.
    async fn streams(&self, c: &ConnectionRef) -> Result<Vec<Stream>>;
    /// Cheap: is anything newer than the cursor?
    async fn check(&self, c: &ConnectionRef, stream: &Stream, at: &Cursor) -> Result<Check>;
    /// One page of what is newer than the cursor.
    async fn changes(&self, c: &ConnectionRef, stream: &Stream, at: &Cursor) -> Result<Page>;
    /// One item by its number, as `changes` would give it.
    async fn item(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        number: i64,
    ) -> Result<serde_json::Value>;
    /// Make sure the provider tells this connection of changes to `streams` (GitLab: one hook a
    /// project, repaired when disabled). Called at each reconciliation, after `streams`.
    async fn watch(&self, _c: &ConnectionRef, _streams: &[Stream]) -> Result<()> {
        Ok(())
    }
    /// Whether nothing tells this connection of changes, so only reading finds them (GitLab with
    /// a read-only token adds no hook): it is reconciled at a steady, shorter interval.
    async fn polled(&self, _c: &ConnectionRef) -> bool {
        false
    }
    /// Names to show for streams whose id is not one (Slack's channels), as last listed.
    async fn labels(&self, _c: &ConnectionRef) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

/// Checking the provider's deliveries.
pub trait Webhook: Send + Sync {
    /// The header that carries a delivery's signature.
    fn signature_header(&self) -> &'static str;
    /// The header that names a delivery's kind of event.
    fn kind_header(&self) -> &'static str;
    /// Check a delivery's signature over its exact bytes and say what it is about.
    fn verify_webhook(&self, kind: &str, signature: &str, body: &[u8]) -> Result<ConnectorEvent>;
    /// What a verified delivery asks of its connection.
    fn meaning(&self, event: &ConnectorEvent) -> Meaning;
    /// Check a delivery from its headers (by lower-case name) and exact bytes. The default reads
    /// the signature and kind from their headers.
    fn verify_delivery(
        &self,
        header: &dyn Fn(&str) -> Option<String>,
        body: &[u8],
    ) -> Result<ConnectorEvent> {
        let signature = header(self.signature_header())
            .ok_or_else(|| ConnectorError::Refused("the delivery is not signed".into()))?;
        let kind = header(self.kind_header()).ok_or_else(|| {
            ConnectorError::Invalid(format!("the {} header is missing", self.kind_header()))
        })?;
        self.verify_webhook(&kind, &signature, body)
    }
    /// What can be checked from the headers alone, before the body is read (GitLab's token).
    fn precheck(&self, _header: &dyn Fn(&str) -> Option<String>) -> Result<()> {
        Ok(())
    }
    /// Deliveries come from addresses many customers share (gitlab.com): limit them per verified
    /// connection, not per address, and answer `410 Gone` for a connection nobody has, so that
    /// the provider turns that hook off.
    fn shared_senders(&self) -> bool {
        false
    }
}

/// Doing something at the provider.
#[async_trait]
pub trait Write: Send + Sync {
    /// Do `op` once under `key`: if it was done before, answer what it made then.
    async fn write(&self, c: &ConnectionRef, op: &ProviderOp, key: &EffectKey) -> Result<Receipt>;
}

/// A connector with every ability, as GitHub's is.
pub trait ConnectorGateway: Connect + SyncSource + Webhook + Write {}

impl<T: Connect + SyncSource + Webhook + Write> ConnectorGateway for T {}
