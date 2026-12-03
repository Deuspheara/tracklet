//! What a connector is, as data: the screens draw a connection page from it and the server routes
//! by it (ADR 0030). Nothing here calls anything.
//!
//! Owns: `Description`, `Ability`, `SignIn`, `Resources`.
//! Not allowed: secrets, or anything that differs per workspace.
use crate::Provider;
use serde::Serialize;

/// What a connector can do. A registered connector has the abilities it was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    /// The person is sent to the provider and back.
    Connect,
    /// What changed is read, and read again to catch what a delivery missed.
    Sync,
    /// The provider's deliveries are checked and kept.
    Webhook,
    /// Something is done at the provider (a comment).
    Write,
}

/// How a person signs in to connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignIn {
    /// An app installed on an account of the provider (GitHub). No token is kept.
    AppInstall,
    /// OAuth: the provider gives tokens (kept in the token vault, phase 4).
    Oauth,
    /// Nothing to sign in to (the stand-in).
    None,
}

/// What a connector reads, named for the screens: repositories, channels, projects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Resources {
    /// One of them, in lower case: "repository".
    pub one: &'static str,
    /// Several: "repositories".
    pub many: &'static str,
    /// Where one is seen at the provider; `{}` stands for its name.
    pub url: Option<&'static str>,
    /// Teams may each choose among them.
    pub per_team: bool,
    /// A team that chose nothing takes all of them (repositories); otherwise none (Slack's
    /// channels, Sentry's projects: ADR 0032).
    pub default_all: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Description {
    pub id: Provider,
    pub name: &'static str,
    /// One line for the list of connections.
    pub summary: &'static str,
    pub sign_in: SignIn,
    /// Filled in from what is registered: see `Registered::description`.
    pub abilities: Vec<Ability>,
    /// The events its webhook keeps to apply.
    pub events: Vec<&'static str>,
    pub resources: Option<Resources>,
    /// The server's environment variables that turn it on.
    pub settings: Vec<&'static str>,
    /// The hosts of the links it makes on issues.
    pub link_hosts: Vec<&'static str>,
    /// A settings page of its own, beside the generic one (`github`: `/settings/github`).
    pub page: Option<&'static str>,
    /// Where its webhook is delivered, when it has one.
    pub webhook_path: Option<&'static str>,
    /// Its tokens are the grant of the person who connected (GitLab): they go when that person
    /// leaves. Not so for an installation's tokens (Slack, Sentry: ADR 0032).
    pub personal_grant: bool,
}
