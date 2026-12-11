//! Sentry: the integration app (`SENTRY_*`) and the browser app's DSN (`SENTRY_WEB_DSN`).
//!
//! Owns: `SentryConfig`, `WebDsn` and their reading. Must not: call Sentry.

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

pub(super) fn sentry(var: &impl Fn(&str) -> Option<String>) -> Option<SentryConfig> {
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
