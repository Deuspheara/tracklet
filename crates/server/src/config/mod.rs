//! Server settings, read from the environment only, and the checks that refuse unsafe ones.
//!
//! Owns: `Config` (what the server reads at start) and, one file per subject, the groups it holds
//! (`mail`, `storage`, `auth`, `gitlab`, `slack`, `teams`, `sentry`, `model`, `temporal`, `apps`,
//! `review`, `inbound`), `vars` (typed readers) and `validate` (`Config::validate`: a server
//! started with `DEV_AUTH` on a network address, or with SMTP credentials over plain text, must
//! not start). Must not: read the environment anywhere else, or call any service.
use crate::push::{ApnsConfig, FcmConfig};
use std::env;

mod apps;
mod auth;
mod github;
mod gitlab;
mod inbound;
mod mail;
mod model;
mod review;
mod sentry;
mod slack;
mod storage;
mod teams;
mod temporal;
mod validate;
mod vars;
mod vault;

pub use apps::{AppVersion, MinApps};
pub use auth::{AuthLimits, MIN_SECRET_KEY};
pub use gitlab::GitLabConfig;
pub use inbound::InboundMailConfig;
pub use mail::{DEFAULT_MAIL_FROM, SmtpConfig, SmtpTls};
pub use model::{DEFAULT_MODEL, ModelConfig};
pub use review::ReviewConfig;
pub use sentry::{SentryConfig, WebDsn};
pub use slack::SlackConfig;
pub use storage::S3Config;
pub use teams::TeamsConfig;
pub use temporal::TemporalConfig;
pub use validate::is_loopback_bind;

use apps::{android_apps, min_app};
use github::github_app;
use gitlab::gitlab;
use sentry::sentry;
use slack::slack;
use teams::teams;
use vars::{decoded, flag, list, parse_num};
use vault::vault_keys;

#[cfg(test)]
mod tests;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub nats_url: Option<String>,
    pub bind_addr: String,
    pub public_url: String,
    pub smtp: SmtpConfig,
    /// Where mail goes when `smtp` fails. Absent unless `SMTP_FALLBACK_HOST` is set.
    pub smtp_fallback: Option<SmtpConfig>,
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
    /// `FRONT_PROVIDER`: whose service the traffic to this server passes through before reaching
    /// it, for the privacy page to say.
    pub front_provider: Option<String>,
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
    /// `MAIL_NOTIFICATIONS_PER_MONTH`: notification mails one free workspace may send in a month (UTC),
    /// 0 for no limit (the default). One somebody pays for (`billing::workspace_pays`) has none. Sign-in and erase codes are never counted against it.
    pub notification_mail_limit: i64,
    /// `MAIL_IMMEDIATE_DELAY_SECS`: how long an unread notification waits before the immediate
    /// mode mails it, 60 to 300 (the default is the shortest), in milliseconds here.
    pub notification_mail_delay_ms: i64,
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
        let default_bind = if dev_auth {
            "127.0.0.1:8080"
        } else {
            "0.0.0.0:8080"
        };
        let smtp = SmtpConfig::read(&var);
        Config {
            database_url: var("DATABASE_URL")
                .unwrap_or_else(|| "postgres://tracklet:tracklet@localhost:5432/tracklet".into()),
            nats_url: var("NATS_URL"),
            bind_addr: var("BIND_ADDR").unwrap_or_else(|| default_bind.into()),
            public_url: var("PUBLIC_URL")
                .unwrap_or_else(|| "http://localhost:8080".into())
                .trim_end_matches('/')
                .to_string(),
            smtp_fallback: mail::fallback(&var, &smtp),
            smtp,
            s3: S3Config::read(&var),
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
            auth_limits: AuthLimits::read(&var),
            support_email: var("SUPPORT_EMAIL").map(|v| v.trim().to_string()),
            operator_name: var("OPERATOR_NAME"),
            backup_keep_days: var("BACKUP_KEEP_DAYS").and_then(|v| v.parse().ok()),
            offsite_provider: var("OFFSITE_PROVIDER").filter(|v| !v.trim().is_empty()),
            front_provider: var("FRONT_PROVIDER").filter(|v| !v.trim().is_empty()),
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
            temporal: TemporalConfig::read(&var),
            sync_times: crate::integrations::SyncTimes::with_floor(
                var("SYNC_FLOOR_SECS").and_then(|v| v.parse().ok()),
            ),
            model: ModelConfig::read(&var),
            ai_ceilings: crate::ai::limits::Ceilings::from_vars(&var),
            billing: match crate::billing::Quotas::from_vars(&var) {
                Ok(_) => crate::billing::BillingConfig::from_vars(&var),
                Err(why) => crate::billing::BillingConfig::Invalid(why),
            },
            quotas: crate::billing::Quotas::from_vars(&var).unwrap_or_default(),
            alert_email: var("OPERATOR_ALERT_EMAIL").map(|v| v.trim().to_string()),
            notification_mail_limit: parse_num(var("MAIL_NOTIFICATIONS_PER_MONTH"), 0),
            notification_mail_delay_ms: parse_num(var("MAIL_IMMEDIATE_DELAY_SECS"), 60i64)
                .clamp(60, 300)
                * 1000,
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
}
