//! What workflows and the server need from an outside product, whoever does the work: sign-in,
//! asking what changed, reading it, writing, and checking its webhooks
//! (the integrations design).
//!
//! Owns: `ConnectorGateway` and the types it speaks in, `ConnectorError`.
//! Parts: `github` (a GitHub App called directly), `fake` (a stand-in for tests).
//! Not allowed: product rules (what a pull request means for an issue), storage, workflows.
#[cfg(feature = "fake")]
pub mod fake;
pub mod github;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Github,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Provider::Github => "github",
        }
    }
}

/// One connected account of a provider: for GitHub, an installation of the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionRef {
    pub provider: Provider,
    pub external_id: String,
}

/// What came back from the provider after the person agreed. Nothing in it is trusted.
#[derive(Clone, Debug, Default)]
pub struct ConnectReturn {
    /// Proves who agreed; exchanged once.
    pub code: String,
    /// What the browser says was installed. GitHub warns that it can be forged.
    pub claimed_id: String,
}

/// A connection the provider confirmed to belong to whoever agreed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connected {
    pub connection: ConnectionRef,
    /// The account's name at the provider, to show.
    pub account: String,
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

#[async_trait]
pub trait ConnectorGateway: Send + Sync {
    /// Where to send the person; `state` comes back with them.
    fn begin_connect(&self, state: &str) -> Result<String>;
    /// What came back, checked with the provider: nothing from the browser is taken on trust.
    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected>;
    async fn disconnect(&self, c: &ConnectionRef) -> Result<()>;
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
    /// Do `op` once under `key`: if it was done before, answer what it made then.
    async fn write(&self, c: &ConnectionRef, op: &ProviderOp, key: &EffectKey) -> Result<Receipt>;
    /// Check a delivery's signature over its exact bytes and say what it is about.
    fn verify_webhook(&self, kind: &str, signature: &str, body: &[u8]) -> Result<ConnectorEvent>;
}
