//! Server settings, read from the environment only, and the checks that refuse unsafe ones.
//!
//! Owns: `Config`, `S3Config`, `SmtpConfig`, `AuthLimits`, `Config::validate` (a server started
//! with `DEV_AUTH` on a network address, or with SMTP credentials over plain text, must not start).
use crate::push::{ApnsConfig, FcmConfig};
use base64::Engine;
use std::env;
use std::net::ToSocketAddrs;
use std::path::PathBuf;

/// The one address that signs in with a fixed code, and the one workspace it reaches. A part
/// left out is empty here, and refused by `Config::validate`.
#[derive(Clone)]
pub struct ReviewConfig {
    /// Lowercase.
    pub email: String,
    /// Six digits.
    pub code: String,
    /// The workspace's slug.
    pub workspace: String,
}

/// The code stays out of logs.
impl std::fmt::Debug for ReviewConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReviewConfig")
            .field("workspace", &self.workspace)
            .finish_non_exhaustive()
    }
}

impl ReviewConfig {
    fn read(var: &impl Fn(&str) -> Option<String>) -> Option<ReviewConfig> {
        let parts = ["REVIEW_EMAIL", "REVIEW_CODE", "REVIEW_WORKSPACE"].map(var);
        parts.iter().any(Option::is_some).then(|| {
            let [email, code, workspace] = parts.map(Option::unwrap_or_default);
            ReviewConfig {
                email: email.trim().to_lowercase(),
                code: code.trim().to_string(),
                workspace: workspace.trim().to_string(),
            }
        })
    }

    fn check(&self) -> Result<(), String> {
        if self.email.is_empty() || self.code.is_empty() || self.workspace.is_empty() {
            return Err("set REVIEW_EMAIL, REVIEW_CODE and REVIEW_WORKSPACE, or none".into());
        }
        if crate::auth::normalize_email(&self.email).is_none() {
            return Err("REVIEW_EMAIL is not an address".into());
        }
        let digits: Vec<i32> = self
            .code
            .chars()
            .filter_map(|c| c.to_digit(10).map(|d| d as i32))
            .collect();
        // One digit over and over, or each one more or one less than the last.
        let steps: Vec<i32> = digits.windows(2).map(|w| w[1] - w[0]).collect();
        let obvious = steps.iter().all(|s| *s == steps[0] && s.abs() <= 1);
        if self.code.len() != 6 || digits.len() != 6 || obvious {
            return Err("REVIEW_CODE must be six digits that are not a plain run".into());
        }
        Ok(())
    }
}

/// Issues from email (`inbound`): the domain of the teams' addresses, the secret the mail
/// provider signs each forwarded mail with, and the name the receiving mail server writes in its
/// `Authentication-Results` header. All three, or the feature is off.
#[derive(Clone)]
pub struct InboundMailConfig {
    /// Lowercase, such as `in.tracklet.example`.
    pub domain: String,
    pub secret: String,
    /// Lowercase.
    pub authserv: String,
}

/// The secret stays out of logs.
impl std::fmt::Debug for InboundMailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InboundMailConfig")
            .field("domain", &self.domain)
            .field("authserv", &self.authserv)
            .finish_non_exhaustive()
    }
}

impl InboundMailConfig {
    fn read(var: &impl Fn(&str) -> Option<String>) -> Option<InboundMailConfig> {
        let parts = [
            "INBOUND_DOMAIN",
            "INBOUND_MAIL_SECRET",
            "INBOUND_MAIL_AUTHSERV",
        ]
        .map(var);
        parts.iter().any(Option::is_some).then(|| {
            let [domain, secret, authserv] = parts.map(Option::unwrap_or_default);
            InboundMailConfig {
                domain: domain.trim().trim_end_matches('.').to_ascii_lowercase(),
                secret: secret.trim().to_string(),
                authserv: authserv.trim().to_ascii_lowercase(),
            }
        })
    }

    fn check(&self) -> Result<(), String> {
        let name = |d: &str| {
            d.contains('.')
                && d.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        };
        if !name(&self.domain) {
            return Err("INBOUND_DOMAIN must be a domain name, such as in.tracklet.example".into());
        }
        if self.secret.len() < 32 {
            return Err("INBOUND_MAIL_SECRET must be at least 32 characters".into());
        }
        if self.authserv.is_empty() || self.authserv.contains(char::is_whitespace) {
            return Err("INBOUND_MAIL_AUTHSERV must be the receiving mail server's name".into());
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub nats_url: Option<String>,
    pub bind_addr: String,
    pub public_url: String,
    pub smtp: SmtpConfig,
    pub s3: Option<S3Config>,
    /// `S3_PUBLIC_ENDPOINT`: the address clients reach the object store at (presigned URLs), when
    /// it differs from the endpoint the server itself uses.
    pub s3_public_endpoint: Option<String>,
    pub retention_days: i64,
    pub dev_auth: bool,
    /// `DEV_AUTH_ALLOW_PUBLIC_BIND`: keep `DEV_AUTH` although other machines may reach the server
    /// (a container whose port is only published on the host's loopback).
    pub dev_auth_allow_public_bind: bool,
    pub instance_id: String,
    /// Requests per second allowed per token.
    pub rate_limit_per_sec: f64,
    /// Who may create an account by signing in: addresses (`a@b.com`) and domains (`@b.com`),
    /// lowercase. Empty: anyone. Existing accounts and invited addresses may always sign in.
    pub signup_allowed: Vec<String>,
    /// Reverse proxies in front of the server that each append to `X-Forwarded-For`. 0: the
    /// header is ignored and the peer address counts.
    pub trusted_proxy_hops: usize,
    pub auth_limits: AuthLimits,
    /// `SUPPORT_EMAIL`: where people reach whoever runs the server. Without it the privacy,
    /// support and account deletion pages are not published (`public_pages`).
    pub support_email: Option<String>,
    /// `OPERATOR_NAME`: who those pages name as running it.
    pub operator_name: Option<String>,
    /// `BACKUP_KEEP_DAYS`: how long the deployment keeps its backups, for those pages to say.
    pub backup_keep_days: Option<u32>,
    /// `OFFSITE_PROVIDER`: who keeps the deployment's copies of backups elsewhere, for the
    /// privacy page to say. Set only where such copies are made (`deploy/compose.offsite.yml`).
    pub offsite_provider: Option<String>,
    /// `REVIEW_EMAIL`, `REVIEW_CODE`, `REVIEW_WORKSPACE`: the store reviewers' way in
    /// (`review`). Off unless all three are set.
    pub review: Option<ReviewConfig>,
    /// `INBOUND_DOMAIN`, `INBOUND_MAIL_SECRET`, `INBOUND_MAIL_AUTHSERV`: issues from email
    /// (`inbound`); off unless all three are set.
    pub inbound_mail: Option<InboundMailConfig>,
    /// `SECRET_KEY`: derives the webhook secrets. Without it the GitHub integration is off.
    pub secret_key: Option<String>,
    /// `GITHUB_APP_*`: the GitHub App connections are made through. `None` without them.
    pub github_app: Option<connectors::github::Settings>,
    /// `TOKEN_VAULT_KEYS_FILE` (or `TOKEN_VAULT_KEYS` itself, for development): the token vault's
    /// versioned keys (ADR 0031). `None`: connectors that keep tokens are not configured.
    pub vault_keys: Option<crate::vault::VaultKeys>,
    /// Why the vault keys could not be read, refused by `validate`.
    pub vault_problem: Option<String>,
    /// `GITLAB_URL`, `GITLAB_CLIENT_ID`, `GITLAB_CLIENT_SECRET`: the GitLab application
    /// connections are made through, or `GITLAB_URL` alone for read-only personal access tokens.
    /// `None` without any of them.
    pub gitlab: Option<GitLabConfig>,
    /// `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET`, `SLACK_SIGNING_SECRET`, `SLACK_APP_ID`: the Slack
    /// app (ADR 0032). `None` without them.
    pub slack: Option<SlackConfig>,
    /// `TEAMS_APP_ID`, `TEAMS_APP_SECRET`, `TEAMS_TENANT_ID`: the Teams bot (ADR 0035). `None`
    /// without them.
    pub teams: Option<TeamsConfig>,
    /// `SENTRY_URL`, `SENTRY_CLIENT_ID`, `SENTRY_CLIENT_SECRET`, `SENTRY_APP_SLUG`: the Sentry
    /// integration (ADR 0032). `None` without them.
    pub sentry: Option<SentryConfig>,
    /// `SENTRY_WEB_DSN`: where the browser app reports its errors, through this server
    /// (`web::errors`). `None`: the app reports nothing.
    pub web_dsn: Option<WebDsn>,
    /// Why `SENTRY_WEB_DSN` could not be read, refused by `validate`.
    pub web_dsn_problem: Option<String>,
    /// `SENTRY_ENVIRONMENT`: the environment reports are filed under; `production` by default,
    /// whatever the version (a beta on the production server is `production`).
    pub sentry_environment: String,
    /// `SENTRY_DSN` (with `SENTRY_ENVIRONMENT` and the image's `TRACKLET_BUILD`,
    /// `TRACKLET_COMMIT`): where the server and worker send their error reports (ADR 0033).
    /// `None`, sending nothing, without it.
    pub error_reports: Option<telemetry::errors::Settings>,
    /// `IMPORT_ALLOW_PRIVATE`: let imports call the server's own networks (tests and
    /// self-hosted trackers on a private network). Off.
    pub import_allow_private: bool,
    /// `CONNECTOR_STAND_IN=1`: also offer the stand-in connector, which reaches nothing outside
    /// (tests, captures and trials; ADR 0030). Off by default.
    pub stand_in: bool,
    /// `TEMPORAL_ADDRESS` (`host:port`), `TEMPORAL_NAMESPACE`: where background workflows run.
    /// `None`: connections and agent runs are recorded but wait.
    pub temporal: Option<TemporalConfig>,
    /// How often connections are reconciled; `SYNC_FLOOR_SECS` sets the longest wait.
    pub sync_times: crate::integrations::SyncTimes,
    /// `ANTHROPIC_API_KEY` (and `AI_MODEL`, `ANTHROPIC_API_URL`): the model agent runs use.
    /// `None`: no runs; tools stay available over MCP.
    pub model: Option<ModelConfig>,
    /// `AI_MAX_*`: the most a workspace can set each limit of its agents to (`ai::limits`).
    pub ai_ceilings: crate::ai::limits::Ceilings,
    /// `BILLING` and what it needs: who may start agent runs and store files (`billing`).
    pub billing: crate::billing::BillingConfig,
    /// What the plan and its absence give, while billing is on.
    pub quotas: crate::billing::Quotas,
    /// `OPERATOR_ALERT_EMAIL`: who is mailed when background work stops moving.
    pub alert_email: Option<String>,
    /// `WEBHOOK_PERIOD_MS`: how often outgoing webhooks are looked for (5 s). The connectors'
    /// tests shorten it; 200 ms at the least.
    pub webhook_period: std::time::Duration,
    /// `READ_CACHE_MB`, in bytes: how much memory the web API's copies of workspaces may take.
    pub read_cache_bytes: usize,
    /// `READ_CACHE_WARM`: how many of the workspaces changed last are loaded at start.
    pub read_cache_warm: usize,
    /// `APPLE_APP_IDS`: `TEAMID.bundle.id` of the apps that may open this server's links.
    pub apple_apps: Vec<String>,
    /// `ANDROID_APP_CERTS`: Android packages and the SHA-256 fingerprints of their signing
    /// certificates, written `package=AA:BB:…`.
    pub android_apps: Vec<(String, Vec<String>)>,
    /// `APNS_KEY` (the `.p8` file in base64), `APNS_KEY_ID`, `APNS_TEAM_ID` and `APNS_TOPIC`:
    /// push to iPhones. `None` without a key.
    pub apns: Option<ApnsConfig>,
    /// `FCM_SERVICE_ACCOUNT` (the Firebase service account file in base64): push to Android.
    pub fcm: Option<FcmConfig>,
    /// `MIN_IOS_APP`, `MIN_ANDROID_APP`: the oldest versions of the phone apps still answered.
    pub min_apps: MinApps,
    /// `WEBHOOK_BIND_ADDR`: a second listener that serves only the webhooks.
    pub webhook_bind_addr: Option<String>,
    /// `WEBHOOK_PUBLIC_URL`: where webhook senders reach this server, when not `PUBLIC_URL`.
    pub webhook_public_url: Option<String>,
    /// `WEBHOOK_ALLOW_PRIVATE`: let outgoing webhooks call plain HTTP and addresses of the
    /// server's own networks.
    pub webhook_allow_private: bool,
    /// `OAUTH_DYNAMIC_REGISTRATION` (on unless `0` or `false`): AI assistants may register
    /// themselves as OAuth clients (RFC 7591).
    pub oauth_dynamic_registration: bool,
    /// `LINK_PREVIEWS` (on unless `0` or `false`): previews of links to the allow-listed providers
    /// (`previews`), which the server then asks about those links.
    pub link_previews: bool,
    /// Tests only, never from the environment: one endpoint that stands in for every preview
    /// provider and serves their thumbnails, on any address.
    pub link_preview_endpoint: Option<String>,
    /// Fetch Client ID Metadata Documents from private addresses. Tests only: never read from
    /// the environment.
    pub oauth_fetch_private: bool,
}

/// The model agents run on.
#[derive(Clone)]
pub struct ModelConfig {
    pub api_key: String,
    /// `https://api.anthropic.com`, or a stand-in.
    pub api_url: String,
    pub model: String,
}

/// The model asked for unless `AI_MODEL` says otherwise.
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";

impl std::fmt::Debug for ModelConfig {
    /// Without the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelConfig")
            .field("api_url", &self.api_url)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

/// Where Temporal is.
#[derive(Clone, Debug)]
pub struct TemporalConfig {
    pub address: String,
    pub namespace: String,
    /// `TEMPORAL_TASK_QUEUE`: the queue server and worker meet on (tests use their own).
    pub task_queue: String,
}

/// The server's GitLab application (ADR 0031), or only its instance: with `GITLAB_URL` and no
/// application, GitLab connects with read-only personal access tokens and adds no hooks.
#[derive(Clone)]
pub struct GitLabConfig {
    /// `GITLAB_URL`: the instance, `https://gitlab.com` by default.
    pub url: String,
    /// Empty when the server has no GitLab application (tokens only).
    pub client_id: String,
    pub client_secret: String,
    /// `GITLAB_UNSIGNED_HOOKS=1`: take hook deliveries without a signature (GitLab before 19).
    pub unsigned_hooks: bool,
    /// `GITLAB_TOKEN_URL`: the instance read with personal access tokens, when it is not `url`
    /// (a corporate GitLab while OAuth stays on gitlab.com). `None`: `url`.
    pub token_url: Option<String>,
}

impl GitLabConfig {
    /// The `https://` address links to the instance of the connection `external_id`
    /// (`host:user`) point to: the token instance's, or `url`'s.
    pub fn link_base(&self, external_id: &str) -> String {
        let https = |u: &str| {
            let host = u
                .strip_prefix("https://")
                .or_else(|| u.strip_prefix("http://"))
                .unwrap_or(u);
            format!("https://{}", host.trim_end_matches('/'))
        };
        let host = external_id.rsplit_once(':').map_or("", |(h, _)| h);
        match &self.token_url {
            Some(t) if https(t) == format!("https://{host}") => https(t),
            _ => https(&self.url),
        }
    }

    /// Every instance this server reads: `url`, and `token_url` when it is another.
    pub fn instances(&self) -> Vec<&str> {
        let mut all = vec![self.url.as_str()];
        all.extend(self.token_url.as_deref().filter(|t| *t != self.url));
        all
    }
}

impl std::fmt::Debug for GitLabConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitLabConfig")
            .field("url", &self.url)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

fn gitlab(var: &impl Fn(&str) -> Option<String>) -> Option<GitLabConfig> {
    if var("GITLAB_CLIENT_ID").is_none()
        && var("GITLAB_CLIENT_SECRET").is_none()
        && var("GITLAB_URL").is_none()
        && var("GITLAB_TOKEN_URL").is_none()
    {
        return None;
    }
    Some(GitLabConfig {
        url: var("GITLAB_URL")
            .unwrap_or_else(|| "https://gitlab.com".into())
            .trim_end_matches('/')
            .to_string(),
        client_id: var("GITLAB_CLIENT_ID").unwrap_or_default(),
        client_secret: var("GITLAB_CLIENT_SECRET").unwrap_or_default(),
        unsigned_hooks: var("GITLAB_UNSIGNED_HOOKS").is_some_and(|v| v.trim() == "1"),
        token_url: var("GITLAB_TOKEN_URL").map(|u| u.trim_end_matches('/').to_string()),
    })
}

/// The server's Slack app (ADR 0032).
#[derive(Clone)]
pub struct SlackConfig {
    pub client_id: String,
    pub client_secret: String,
    pub signing_secret: String,
    pub app_id: String,
    /// `SLACK_API_URL`, `SLACK_WEB_URL`: a stand-in's addresses, taken only with
    /// `CONNECTOR_STAND_IN=1`; Slack's own otherwise.
    pub api_url: String,
    pub web_url: String,
}

impl std::fmt::Debug for SlackConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlackConfig")
            .field("client_id", &self.client_id)
            .field("app_id", &self.app_id)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

fn slack(var: &impl Fn(&str) -> Option<String>, stand_in: bool) -> Option<SlackConfig> {
    let id = var("SLACK_CLIENT_ID")?;
    let address = |k: &str, default: &str| {
        var(k)
            .filter(|_| stand_in)
            .unwrap_or_else(|| default.into())
    };
    Some(SlackConfig {
        client_id: id,
        client_secret: var("SLACK_CLIENT_SECRET").unwrap_or_default(),
        signing_secret: var("SLACK_SIGNING_SECRET").unwrap_or_default(),
        app_id: var("SLACK_APP_ID").unwrap_or_default(),
        api_url: address("SLACK_API_URL", "https://slack.com/api"),
        web_url: address("SLACK_WEB_URL", "https://slack.com"),
    })
}

/// The server's Teams bot (ADR 0035): an Entra app registration and an Azure Bot of the
/// operator's tenant.
#[derive(Clone)]
pub struct TeamsConfig {
    pub app_id: String,
    pub app_secret: String,
    pub tenant_id: String,
    /// `TEAMS_LOGIN_URL`, `TEAMS_OPENID_URL`: a stand-in's addresses, taken only with
    /// `CONNECTOR_STAND_IN=1`; Microsoft's own otherwise.
    pub login_url: String,
    pub openid_url: String,
    /// `CONNECTOR_STAND_IN=1`: any `serviceUrl` is taken (a stand-in's), never in production.
    pub stand_in: bool,
}

impl std::fmt::Debug for TeamsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TeamsConfig")
            .field("app_id", &self.app_id)
            .field("tenant_id", &self.tenant_id)
            .field("login_url", &self.login_url)
            .finish_non_exhaustive()
    }
}

fn teams(var: &impl Fn(&str) -> Option<String>, stand_in: bool) -> Option<TeamsConfig> {
    let id = var("TEAMS_APP_ID")?;
    let address = |k: &str, default: &str| {
        var(k)
            .filter(|_| stand_in)
            .unwrap_or_else(|| default.into())
    };
    Some(TeamsConfig {
        app_id: id.trim().to_string(),
        app_secret: var("TEAMS_APP_SECRET").unwrap_or_default(),
        tenant_id: var("TEAMS_TENANT_ID")
            .map(|t| t.trim().to_string())
            .unwrap_or_default(),
        login_url: address("TEAMS_LOGIN_URL", "https://login.microsoftonline.com"),
        openid_url: address(
            "TEAMS_OPENID_URL",
            "https://login.botframework.com/v1/.well-known/openidconfiguration",
        ),
        stand_in,
    })
}

/// The server's Sentry integration (ADR 0032).
#[derive(Clone)]
pub struct SentryConfig {
    /// `SENTRY_URL`: `https://sentry.io` by default, or a self-hosted Sentry.
    pub url: String,
    pub client_id: String,
    pub client_secret: String,
    pub slug: String,
    /// Where people see Sentry's issues, when not `url` (tests: a stand-in over plain HTTP).
    pub link_url: Option<String>,
    /// `SENTRY_REGION_URLS`: the data regions' addresses, separated by commas; empty: sentry.io's
    /// US and EU regions for sentry.io, else `url` itself (ADR 0032).
    pub regions: Vec<String>,
}

impl std::fmt::Debug for SentryConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SentryConfig")
            .field("url", &self.url)
            .field("client_id", &self.client_id)
            .field("slug", &self.slug)
            .finish_non_exhaustive()
    }
}

fn sentry(var: &impl Fn(&str) -> Option<String>) -> Option<SentryConfig> {
    let id = var("SENTRY_CLIENT_ID")?;
    Some(SentryConfig {
        url: var("SENTRY_URL")
            .unwrap_or_else(|| "https://sentry.io".into())
            .trim_end_matches('/')
            .to_string(),
        client_id: id,
        client_secret: var("SENTRY_CLIENT_SECRET").unwrap_or_default(),
        slug: var("SENTRY_APP_SLUG").unwrap_or_default(),
        link_url: None,
        regions: var("SENTRY_REGION_URLS")
            .map(|v| {
                v.split(',')
                    .map(|r| r.trim().to_string())
                    .filter(|r| !r.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// A Sentry project's DSN, and where its reports are posted (Sentry's envelope endpoint).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebDsn {
    /// As given: `https://<key>@<host>/<project>`. The page knows it too; it is no secret.
    pub dsn: String,
    /// `https://<host>/api/<project>/envelope/?sentry_key=<key>&sentry_version=7`.
    pub envelope_url: String,
}

impl WebDsn {
    pub fn parse(dsn: &str) -> Result<WebDsn, String> {
        let bad =
            || "SENTRY_WEB_DSN is not a Sentry DSN (https://<key>@<host>/<project>)".to_string();
        let url = url::Url::parse(dsn.trim()).map_err(|_| bad())?;
        let key = url.username();
        let host = url.host_str().ok_or_else(bad)?;
        let path = url.path().trim_end_matches('/');
        let (prefix, project) = path.rsplit_once('/').ok_or_else(bad)?;
        let scheme = url.scheme();
        if key.is_empty()
            || !matches!(scheme, "http" | "https")
            || project.is_empty()
            || !project.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(bad());
        }
        let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
        Ok(WebDsn {
            dsn: dsn.trim().to_string(),
            envelope_url: format!(
                "{scheme}://{host}{port}{prefix}/api/{project}/envelope/?sentry_key={key}&sentry_version=7"
            ),
        })
    }
}

/// The vault's keys: from the file `TOKEN_VAULT_KEYS_FILE` names, else `TOKEN_VAULT_KEYS`.
fn vault_keys(
    var: &impl Fn(&str) -> Option<String>,
) -> (Option<crate::vault::VaultKeys>, Option<String>) {
    let text = match var("TOKEN_VAULT_KEYS_FILE") {
        Some(path) => match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(_) => return (None, Some("TOKEN_VAULT_KEYS_FILE cannot be read".into())),
        },
        None => var("TOKEN_VAULT_KEYS"),
    };
    match text.map(|t| crate::vault::VaultKeys::parse(&t)) {
        None => (None, None),
        Some(Ok(keys)) => (Some(keys), None),
        Some(Err(why)) => (None, Some(format!("TOKEN_VAULT_KEYS: {why}"))),
    }
}

/// The app's settings from `GITHUB_APP_*`; `None` unless any of them is set.
fn github_app(var: &impl Fn(&str) -> Option<String>) -> Option<connectors::github::Settings> {
    let value = |name: &str| var(name).unwrap_or_default();
    let names = [
        "GITHUB_APP_ID",
        "GITHUB_APP_SLUG",
        "GITHUB_APP_PRIVATE_KEY",
        "GITHUB_APP_WEBHOOK_SECRET",
        "GITHUB_APP_CLIENT_ID",
        "GITHUB_APP_CLIENT_SECRET",
    ];
    if names.iter().all(|name| var(name).is_none()) {
        return None;
    }
    Some(connectors::github::Settings {
        app_id: value("GITHUB_APP_ID"),
        slug: value("GITHUB_APP_SLUG"),
        private_key: var("GITHUB_APP_PRIVATE_KEY")
            .map(|key| decoded("GITHUB_APP_PRIVATE_KEY", &key))
            .unwrap_or_default(),
        webhook_secret: value("GITHUB_APP_WEBHOOK_SECRET"),
        client_id: value("GITHUB_APP_CLIENT_ID"),
        client_secret: value("GITHUB_APP_CLIENT_SECRET"),
        api_url: var("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".into()),
        web_url: var("GITHUB_WEB_URL").unwrap_or_else(|| "https://github.com".into()),
    })
}

/// The oldest installed apps still answered; none: every version is.
#[derive(Clone, Debug, Default)]
pub struct MinApps {
    pub ios: Option<AppVersion>,
    pub android: Option<AppVersion>,
}

/// A released version such as `1.4.0`; `1.4` is the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppVersion([u32; 3]);

impl AppVersion {
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = [0; 3];
        let mut parts = text.trim().split('.');
        for (at, part) in parts.by_ref().take(3).enumerate() {
            numbers[at] = part.parse().ok()?;
        }
        parts.next().is_none().then_some(Self(numbers))
    }
}

#[derive(Clone, Debug)]
pub struct S3Config {
    pub endpoint: String,
    pub access_key: String,
    pub secret_key: String,
    pub bucket: String,
}

/// How the connection to the mail server is protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmtpTls {
    /// Plain connection upgraded with STARTTLS; fails when the server does not offer it.
    StartTls,
    /// TLS from the first byte (port 465).
    Implicit,
    /// No encryption: only for a local catcher such as mailpit.
    None,
}

#[derive(Clone, Debug)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub tls: SmtpTls,
    pub username: Option<String>,
    pub password: Option<String>,
    /// `From:` of every mail, e.g. `Tracklet <no-reply@example.com>`.
    pub from: String,
    /// Extra PEM root certificate of a mail server with a private certificate.
    pub ca_file: Option<PathBuf>,
}

/// Requests allowed per window on the endpoints that need no session.
#[derive(Clone, Copy, Debug)]
pub struct AuthLimits {
    pub window_secs: u32,
    /// Sign-in mails per email address.
    pub mail_per_email: u32,
    /// Sign-in mails requested from one client address.
    pub mail_per_ip: u32,
    /// Code attempts for one email address.
    pub verify_per_email: u32,
    /// Attempts with a six digit code for one email address in a day.
    pub digit_guesses_per_day: u32,
    /// Code and link attempts from one client address.
    pub verify_per_ip: u32,
}

impl Default for AuthLimits {
    fn default() -> Self {
        AuthLimits {
            window_secs: 15 * 60,
            mail_per_email: 5,
            mail_per_ip: 20,
            verify_per_email: 15,
            digit_guesses_per_day: 20,
            verify_per_ip: 40,
        }
    }
}

/// Shortest `SECRET_KEY` accepted.
pub const MIN_SECRET_KEY: usize = 32;

pub const DEFAULT_MAIL_FROM: &str = "Tracklet <no-reply@tracklet.local>";

/// Comma or space separated values.
fn list(value: Option<String>) -> Vec<String> {
    value
        .map(|v| {
            v.split([',', ' ', ';'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The version in `value`. A server asked to refuse old apps must not start refusing none of
/// them because the number was mistyped.
fn min_app(name: &str, value: Option<String>) -> Option<AppVersion> {
    let value = value.filter(|v| !v.trim().is_empty())?;
    let version = AppVersion::parse(&value);
    assert!(
        version.is_some(),
        "{name}={value} is not a version like 1.4.0"
    );
    version
}

/// `package=fingerprint` entries, gathered by package; entries without a `=` are left out.
fn android_apps(entries: &[String]) -> Vec<(String, Vec<String>)> {
    let mut apps: Vec<(String, Vec<String>)> = vec![];
    for (package, fingerprint) in entries.iter().filter_map(|e| e.split_once('=')) {
        let fingerprint = fingerprint.to_ascii_uppercase();
        match apps.iter_mut().find(|(p, _)| p == package) {
            Some((_, known)) => known.push(fingerprint),
            None => apps.push((package.to_string(), vec![fingerprint])),
        }
    }
    apps
}

fn parse_num<T: std::str::FromStr>(v: Option<String>, default: T) -> T {
    v.and_then(|p| p.trim().parse().ok()).unwrap_or(default)
}

/// A key file given in base64, as an environment variable holds one. Text that is none reads as
/// empty, which the start then refuses by name.
fn decoded(name: &str, value: &str) -> String {
    let compact: String = value.split_whitespace().collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| {
            tracing::error!("{name} is not a file in base64");
            String::new()
        })
}

fn flag(v: Option<String>) -> bool {
    v.is_some_and(|v| v == "1" || v == "true")
}

/// Only what is safe to print: a configuration holds keys and passwords.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("bind_addr", &self.bind_addr)
            .field("public_url", &self.public_url)
            .field("dev_auth", &self.dev_auth)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// Secrets and endpoints come from the environment only.
    pub fn from_env() -> Config {
        Config::from_vars(|k| env::var(k).ok())
    }

    /// Settings as `get` answers them (empty values count as unset).
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Config {
        let var = |k: &str| get(k).filter(|v| !v.is_empty());
        let dev_auth = flag(var("DEV_AUTH"));
        let vault = vault_keys(&var);
        let web_dsn = var("SENTRY_WEB_DSN").map(|v| WebDsn::parse(&v));
        let smtp_port: u16 = parse_num(var("SMTP_PORT"), 1025);
        let default_bind = if dev_auth {
            "127.0.0.1:8080"
        } else {
            "0.0.0.0:8080"
        };
        let limits = AuthLimits::default();
        Config {
            database_url: var("DATABASE_URL")
                .unwrap_or_else(|| "postgres://tracklet:tracklet@localhost:5432/tracklet".into()),
            nats_url: var("NATS_URL"),
            bind_addr: var("BIND_ADDR").unwrap_or_else(|| default_bind.into()),
            public_url: var("PUBLIC_URL")
                .unwrap_or_else(|| "http://localhost:8080".into())
                .trim_end_matches('/')
                .to_string(),
            smtp: SmtpConfig {
                host: var("SMTP_HOST").unwrap_or_else(|| "localhost".into()),
                port: smtp_port,
                tls: match var("SMTP_TLS").as_deref() {
                    Some("starttls") => SmtpTls::StartTls,
                    Some("tls") => SmtpTls::Implicit,
                    Some("none") => SmtpTls::None,
                    // `auto` and anything else: the port says it; unknown ports stay encrypted.
                    _ => match smtp_port {
                        465 => SmtpTls::Implicit,
                        25 | 1025
                            if var("SMTP_USERNAME").is_none()
                                && is_local_mail_host(var("SMTP_HOST").as_deref()) =>
                        {
                            SmtpTls::None
                        }
                        _ => SmtpTls::StartTls,
                    },
                },
                username: var("SMTP_USERNAME"),
                password: var("SMTP_PASSWORD"),
                from: var("SMTP_FROM").unwrap_or_else(|| DEFAULT_MAIL_FROM.into()),
                ca_file: var("SMTP_CA_FILE").map(PathBuf::from),
            },
            s3: var("S3_ENDPOINT").map(|endpoint| S3Config {
                endpoint,
                access_key: var("S3_ACCESS_KEY").unwrap_or_default(),
                secret_key: var("S3_SECRET_KEY").unwrap_or_default(),
                bucket: var("S3_BUCKET").unwrap_or_else(|| "tracklet".into()),
            }),
            s3_public_endpoint: var("S3_PUBLIC_ENDPOINT"),
            retention_days: parse_num(var("RETENTION_DAYS"), 30),
            read_cache_bytes: parse_num::<usize>(var("READ_CACHE_MB"), 256)
                .saturating_mul(1024 * 1024),
            read_cache_warm: parse_num(var("READ_CACHE_WARM"), 0),
            dev_auth,
            dev_auth_allow_public_bind: flag(var("DEV_AUTH_ALLOW_PUBLIC_BIND")),
            instance_id: var("INSTANCE_ID").unwrap_or_else(|| "local".into()),
            rate_limit_per_sec: parse_num(var("RATE_LIMIT_PER_SEC"), 500.0),
            signup_allowed: var("SIGNUP_ALLOWED")
                .map(|v| {
                    v.split([',', ' ', ';'])
                        .map(|s| s.trim().to_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            trusted_proxy_hops: parse_num(var("TRUSTED_PROXY_HOPS"), 0),
            auth_limits: AuthLimits {
                window_secs: parse_num(var("AUTH_WINDOW_SECS"), limits.window_secs).max(1),
                mail_per_email: parse_num(var("AUTH_MAIL_PER_EMAIL"), limits.mail_per_email),
                mail_per_ip: parse_num(var("AUTH_MAIL_PER_IP"), limits.mail_per_ip),
                verify_per_email: parse_num(var("AUTH_VERIFY_PER_EMAIL"), limits.verify_per_email),
                digit_guesses_per_day: parse_num(
                    var("AUTH_DIGIT_GUESSES_PER_DAY"),
                    limits.digit_guesses_per_day,
                ),
                verify_per_ip: parse_num(var("AUTH_VERIFY_PER_IP"), limits.verify_per_ip),
            },
            support_email: var("SUPPORT_EMAIL").map(|v| v.trim().to_string()),
            operator_name: var("OPERATOR_NAME"),
            backup_keep_days: var("BACKUP_KEEP_DAYS").and_then(|v| v.parse().ok()),
            offsite_provider: var("OFFSITE_PROVIDER").filter(|v| !v.trim().is_empty()),
            review: ReviewConfig::read(&var),
            inbound_mail: InboundMailConfig::read(&var),
            secret_key: var("SECRET_KEY"),
            github_app: github_app(&var),
            stand_in: var("CONNECTOR_STAND_IN").is_some_and(|v| v.trim() == "1"),
            vault_keys: vault.0,
            vault_problem: vault.1,
            gitlab: gitlab(&var),
            slack: slack(
                &var,
                var("CONNECTOR_STAND_IN").is_some_and(|v| v.trim() == "1"),
            ),
            teams: teams(
                &var,
                var("CONNECTOR_STAND_IN").is_some_and(|v| v.trim() == "1"),
            ),
            sentry: sentry(&var),
            web_dsn_problem: web_dsn.clone().and_then(Result::err),
            web_dsn: web_dsn.and_then(Result::ok),
            sentry_environment: var("SENTRY_ENVIRONMENT")
                .map(|v| v.trim().to_string())
                .unwrap_or_else(|| "production".into()),
            error_reports: telemetry::errors::Settings::read(var),
            import_allow_private: flag(var("IMPORT_ALLOW_PRIVATE")),
            temporal: var("TEMPORAL_ADDRESS").map(|address| TemporalConfig {
                address,
                namespace: var("TEMPORAL_NAMESPACE").unwrap_or_else(|| "tracklet".into()),
                task_queue: var("TEMPORAL_TASK_QUEUE")
                    .unwrap_or_else(|| crate::integrations::contract::TASK_QUEUE.into()),
            }),
            sync_times: crate::integrations::SyncTimes::with_floor(
                var("SYNC_FLOOR_SECS").and_then(|v| v.parse().ok()),
            ),
            model: var("ANTHROPIC_API_KEY").map(|api_key| ModelConfig {
                api_key,
                api_url: var("ANTHROPIC_API_URL")
                    .unwrap_or_else(|| "https://api.anthropic.com".into())
                    .trim_end_matches('/')
                    .to_string(),
                model: var("AI_MODEL").unwrap_or_else(|| DEFAULT_MODEL.into()),
            }),
            ai_ceilings: crate::ai::limits::Ceilings::from_vars(&var),
            billing: match crate::billing::Quotas::from_vars(&var) {
                Ok(_) => crate::billing::BillingConfig::from_vars(&var),
                Err(why) => crate::billing::BillingConfig::Invalid(why),
            },
            quotas: crate::billing::Quotas::from_vars(&var).unwrap_or_default(),
            alert_email: var("OPERATOR_ALERT_EMAIL").map(|v| v.trim().to_string()),
            webhook_period: std::time::Duration::from_millis(
                var("WEBHOOK_PERIOD_MS")
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(5_000u64)
                    .max(200),
            ),
            apns: var("APNS_KEY").map(|key| ApnsConfig {
                key: decoded("APNS_KEY", &key),
                key_id: var("APNS_KEY_ID").unwrap_or_default(),
                team_id: var("APNS_TEAM_ID").unwrap_or_default(),
                topic: var("APNS_TOPIC").unwrap_or_else(|| "app.tavren.tracklet".into()),
            }),
            fcm: var("FCM_SERVICE_ACCOUNT").map(|account| FcmConfig {
                account: decoded("FCM_SERVICE_ACCOUNT", &account),
            }),
            min_apps: MinApps {
                ios: min_app("MIN_IOS_APP", var("MIN_IOS_APP")),
                android: min_app("MIN_ANDROID_APP", var("MIN_ANDROID_APP")),
            },
            webhook_bind_addr: var("WEBHOOK_BIND_ADDR"),
            webhook_public_url: var("WEBHOOK_PUBLIC_URL")
                .map(|u| u.trim_end_matches('/').to_string()),
            webhook_allow_private: flag(var("WEBHOOK_ALLOW_PRIVATE")),
            oauth_dynamic_registration: !var("OAUTH_DYNAMIC_REGISTRATION")
                .is_some_and(|v| v == "0" || v == "false"),
            oauth_fetch_private: false,
            link_previews: !var("LINK_PREVIEWS").is_some_and(|v| v == "0" || v == "false"),
            link_preview_endpoint: None,
            apple_apps: list(var("APPLE_APP_IDS")),
            android_apps: android_apps(&list(var("ANDROID_APP_CERTS"))),
        }
    }

    /// Refuse settings that would run an unsafe server. Called before anything listens.
    pub fn validate(&self) -> Result<(), String> {
        if self.dev_auth && !self.dev_auth_allow_public_bind && !is_loopback_bind(&self.bind_addr) {
            return Err(format!(
                "refusing to start: DEV_AUTH signs anyone in without a password and BIND_ADDR={} \
                 is reachable from other machines. Unset DEV_AUTH, or set BIND_ADDR=127.0.0.1:<port>. \
                 Only when the port is not reachable from outside (a container published on the \
                 host's loopback) set DEV_AUTH_ALLOW_PUBLIC_BIND=1.",
                self.bind_addr
            ));
        }
        if let Some(apns) = &self.apns
            && (apns.key_id.is_empty() || apns.team_id.is_empty())
        {
            return Err("APNS_KEY needs APNS_KEY_ID and APNS_TEAM_ID".into());
        }
        if self
            .support_email
            .as_deref()
            .is_some_and(|mail| crate::auth::normalize_email(mail).is_none())
        {
            return Err("SUPPORT_EMAIL is not an address".into());
        }
        if let Some(inbound) = &self.inbound_mail {
            inbound.check()?;
        }
        if let Some(review) = &self.review {
            review.check()?;
        }
        if let crate::billing::BillingConfig::Invalid(why) = self.billing {
            return Err(why.into());
        }
        if let Some(app) = &self.github_app {
            let set = [
                &app.app_id,
                &app.slug,
                &app.private_key,
                &app.webhook_secret,
                &app.client_id,
                &app.client_secret,
            ];
            if set.iter().any(|v| v.is_empty()) {
                return Err("set all six GITHUB_APP_ settings (the key in base64), or none".into());
            }
        }
        if let Some(reports) = &self.error_reports {
            reports.check()?;
        }
        if let Some(why) = &self.vault_problem {
            return Err(why.clone());
        }
        if let Some(why) = &self.web_dsn_problem {
            return Err(why.clone());
        }
        if let Some(gitlab) = &self.gitlab {
            // Neither is GitLab with tokens only.
            if gitlab.client_id.is_empty() != gitlab.client_secret.is_empty() {
                return Err(
                    "set both GITLAB_CLIENT_ID and GITLAB_CLIENT_SECRET, or neither".into(),
                );
            }
            if self.vault_keys.is_none() || self.secret_key.is_none() {
                return Err(
                    "GitLab keeps tokens: set TOKEN_VAULT_KEYS_FILE and SECRET_KEY too".into(),
                );
            }
            for (name, url) in [
                ("GITLAB_URL", Some(&gitlab.url)),
                ("GITLAB_TOKEN_URL", gitlab.token_url.as_ref()),
            ] {
                let Some(url) = url else { continue };
                let parsed = url::Url::parse(url).ok();
                if !parsed
                    .is_some_and(|u| matches!(u.scheme(), "https" | "http") && u.path() == "/")
                {
                    return Err(format!(
                        "{name} must be the instance's address, such as https://gitlab.com"
                    ));
                }
            }
        }
        if self.smtp.username.is_some() != self.smtp.password.is_some() {
            return Err("set both SMTP_USERNAME and SMTP_PASSWORD, or neither".into());
        }
        if self.smtp.tls == SmtpTls::None && self.smtp.username.is_some() {
            return Err(
                "refusing to send the SMTP password unencrypted: remove SMTP_TLS=none".into(),
            );
        }
        if self
            .secret_key
            .as_ref()
            .is_some_and(|k| k.len() < MIN_SECRET_KEY)
        {
            return Err(format!(
                "SECRET_KEY is too short: use at least {MIN_SECRET_KEY} random characters \
                 (openssl rand -hex 32)"
            ));
        }
        if self.webhook_bind_addr.as_ref() == Some(&self.bind_addr) {
            return Err("WEBHOOK_BIND_ADDR must differ from BIND_ADDR".into());
        }
        self.smtp
            .from
            .parse::<lettre::message::Mailbox>()
            .map_err(|e| format!("SMTP_FROM is not an address: {e}"))?;
        // Cookies and mailed links are built from it: a server that forgot it would send the
        // session cookie without `Secure`.
        if !self.dev_auth && !self.public_url.starts_with("https://") {
            return Err(format!(
                "refusing to start: PUBLIC_URL={} must be this server's https address. Set \
                 PUBLIC_URL, or DEV_AUTH=1 for a development server.",
                self.public_url
            ));
        }
        Ok(())
    }
}

/// A mail catcher on this machine or on a private container network (a bare host name).
fn is_local_mail_host(host: Option<&str>) -> bool {
    host.is_none_or(|h| h == "127.0.0.1" || h == "::1" || !h.contains('.'))
}

/// Every address `bind` stands for is a loopback address (unresolvable: not loopback).
pub fn is_loopback_bind(bind: &str) -> bool {
    bind.to_socket_addrs().is_ok_and(|addrs| {
        let all: Vec<_> = addrs.collect();
        !all.is_empty() && all.iter().all(|a| a.ip().to_canonical().is_loopback())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(vars: &[(&str, &str)]) -> Config {
        Config::from_vars(|k| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn dev_auth_refuses_a_network_bind() {
        for bind in ["0.0.0.0:8080", "[::]:8080", "192.168.1.10:8080", "nonsense"] {
            let c = config(&[("DEV_AUTH", "1"), ("BIND_ADDR", bind)]);
            assert!(c.validate().unwrap_err().contains("DEV_AUTH"), "{bind}");
        }
    }

    #[test]
    fn dev_auth_is_fine_on_loopback_or_with_the_override() {
        for bind in ["127.0.0.1:8090", "[::1]:8090", "localhost:8080"] {
            let c = config(&[("DEV_AUTH", "1"), ("BIND_ADDR", bind)]);
            assert_eq!(c.validate(), Ok(()), "{bind}");
        }
        // Without BIND_ADDR a dev server listens on loopback only.
        let c = config(&[("DEV_AUTH", "1")]);
        assert_eq!(c.bind_addr, "127.0.0.1:8080");
        assert_eq!(c.validate(), Ok(()));
        let c = config(&[
            ("DEV_AUTH", "1"),
            ("BIND_ADDR", "0.0.0.0:8080"),
            ("DEV_AUTH_ALLOW_PUBLIC_BIND", "1"),
        ]);
        assert_eq!(c.validate(), Ok(()));
    }

    #[test]
    fn a_production_server_listens_everywhere_without_dev_auth() {
        let c = config(&[("PUBLIC_URL", "https://tracklet.example")]);
        assert_eq!(c.bind_addr, "0.0.0.0:8080");
        assert!(!c.dev_auth);
        assert_eq!(c.validate(), Ok(()));
    }

    #[test]
    fn a_production_server_needs_its_https_address() {
        for url in [
            None,
            Some("http://tracklet.example"),
            Some("tracklet.example"),
        ] {
            let vars: Vec<(&str, &str)> = url.map(|u| ("PUBLIC_URL", u)).into_iter().collect();
            let err = config(&vars).validate().unwrap_err();
            assert!(err.contains("PUBLIC_URL"), "{url:?}");
        }
        let dev = config(&[("DEV_AUTH", "1")]);
        assert_eq!(dev.validate(), Ok(()), "a development server stays on http");
    }

    #[test]
    fn smtp_tls_follows_the_port_unless_set() {
        let tls = |vars: &[(&str, &str)]| config(vars).smtp.tls;
        assert_eq!(tls(&[]), SmtpTls::None, "local mailpit");
        assert_eq!(tls(&[("SMTP_HOST", "mailpit")]), SmtpTls::None);
        let host = ("SMTP_HOST", "smtp.example.com");
        assert_eq!(tls(&[host, ("SMTP_PORT", "587")]), SmtpTls::StartTls);
        assert_eq!(tls(&[host, ("SMTP_PORT", "465")]), SmtpTls::Implicit);
        assert_eq!(tls(&[host, ("SMTP_PORT", "25")]), SmtpTls::StartTls);
        assert_eq!(tls(&[host]), SmtpTls::StartTls);
        assert_eq!(
            tls(&[host, ("SMTP_PORT", "2525"), ("SMTP_TLS", "tls")]),
            SmtpTls::Implicit
        );
        // Credentials are never left to a guess.
        assert_eq!(tls(&[("SMTP_USERNAME", "u")]), SmtpTls::StartTls);
    }

    #[test]
    fn smtp_credentials_must_be_complete_and_encrypted() {
        let half = config(&[("SMTP_USERNAME", "u")]);
        assert!(half.validate().unwrap_err().contains("SMTP_PASSWORD"));
        let clear = config(&[
            ("SMTP_USERNAME", "u"),
            ("SMTP_PASSWORD", "p"),
            ("SMTP_TLS", "none"),
        ]);
        assert!(clear.validate().unwrap_err().contains("unencrypted"));
        let bad = config(&[("SMTP_FROM", "not an address")]);
        assert!(bad.validate().unwrap_err().contains("SMTP_FROM"));
    }

    #[test]
    fn the_webhook_key_must_be_long_and_its_listener_its_own() {
        let short = config(&[("SECRET_KEY", "short")]);
        assert!(short.validate().unwrap_err().contains("SECRET_KEY"));
        let long = "k".repeat(MIN_SECRET_KEY);
        let dev = config(&[
            ("DEV_AUTH", "1"),
            ("SECRET_KEY", &long),
            ("WEBHOOK_BIND_ADDR", "0.0.0.0:8091"),
            ("WEBHOOK_PUBLIC_URL", "https://hooks.example.com/"),
        ]);
        assert_eq!(dev.validate(), Ok(()), "only webhooks listen publicly");
        assert_eq!(
            dev.webhook_public_url.as_deref(),
            Some("https://hooks.example.com")
        );
        let same = config(&[("DEV_AUTH", "1"), ("WEBHOOK_BIND_ADDR", "127.0.0.1:8080")]);
        assert!(same.validate().unwrap_err().contains("WEBHOOK_BIND_ADDR"));
    }

    #[test]
    fn signup_list_is_normalised() {
        let c = config(&[("SIGNUP_ALLOWED", " Ada@Example.com, @acme.test ;")]);
        assert_eq!(c.signup_allowed, ["ada@example.com", "@acme.test"]);
    }

    #[test]
    fn review_sign_in_is_off_unless_wholly_set_and_its_code_is_not_plain() {
        let with = |code: Option<&'static str>, workspace: Option<&'static str>| {
            Config::from_vars(move |k| match k {
                "REVIEW_EMAIL" => Some(" Review@Example.test ".into()),
                "REVIEW_CODE" => code.map(Into::into),
                "REVIEW_WORKSPACE" => workspace.map(Into::into),
                _ => None,
            })
        };
        assert!(Config::from_vars(|_| None).review.is_none());
        let review = with(Some("481920"), Some("demo")).review.unwrap();
        assert_eq!(review.email, "review@example.test");
        assert!(!format!("{review:?}").contains("481920"));
        assert_eq!(review.check(), Ok(()));
        assert!(with(Some("481920"), None).validate().is_err());
        assert!(with(None, Some("demo")).validate().is_err());
        for code in ["000000", "123456", "654321", "48192", "4819200", "48192a"] {
            let refused = with(Some(code), Some("demo")).validate();
            assert!(refused.is_err(), "{code}");
        }
    }

    #[test]
    fn the_web_dsn_gives_its_envelope_address() {
        let dsn = WebDsn::parse("https://abc123@o42.ingest.de.sentry.io/4507").unwrap();
        assert_eq!(
            dsn.envelope_url,
            "https://o42.ingest.de.sentry.io/api/4507/envelope/?sentry_key=abc123&sentry_version=7"
        );
        let local = WebDsn::parse("http://k@127.0.0.1:9000/sentry/7/").unwrap();
        assert_eq!(
            local.envelope_url,
            "http://127.0.0.1:9000/sentry/api/7/envelope/?sentry_key=k&sentry_version=7"
        );
        for bad in [
            "o42.ingest.sentry.io/4507",
            "https://o42.ingest.sentry.io/4507",
            "https://k@o42.ingest.sentry.io/",
            "https://k@o42.ingest.sentry.io/web",
            "ftp://k@host/1",
        ] {
            assert!(WebDsn::parse(bad).is_err(), "{bad}");
        }
        let refused = config(&[("SENTRY_WEB_DSN", "nonsense")]).validate();
        assert!(refused.is_err());
        let on = config(&[("SENTRY_WEB_DSN", "https://k@host/1")]);
        assert!(on.web_dsn.is_some());
        assert_eq!(on.sentry_environment, "production");
    }
}
