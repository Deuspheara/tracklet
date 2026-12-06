//! Sentry's integration platform (ADR 0032): one integration per server is installed in a Sentry
//! organisation from Tracklet; its installation token is kept in the server's vault and renewed
//! with a JSON Web Token signed by the client secret (no refresh token is spent); deliveries and
//! the issue-link component's requests are signed with that secret; issues are read and their
//! status set with the installation's token. An issue made from an alert is told to Sentry as an
//! external issue (TRK-191).
//!
//! Sentry keeps its data in regions (US, EU): what belongs to an organisation (its issues and
//! projects) is asked of the organisation's region (`us.sentry.io`, `de.sentry.io`), found once by
//! asking each region for the organisation and then remembered; what belongs to the integration
//! (installing, tokens, verifying, removing) is asked of `Settings::url` (`sentry.io`).
//!
//! Owns: `Sentry`, `Settings`, `Issue`, `description`, `registered`, `signed`, `is_slug`,
//! `regions_for`.
//! Not allowed: product rules (what a status means for an issue), storing a token, logging a
//! token or an answer's body, calling any address but `Settings::url`.
use crate::gitlab::http::{MARGIN_MS, now_ms};
use crate::*;
use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Method, RequestBuilder, StatusCode, header};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

/// Longest answer read.
const MAX_BODY: usize = 4 << 20;
/// Most pages of projects read.
const PROJECT_PAGES: usize = 10;
/// When Sentry does not say how long a token lives (it says eight hours).
const DEFAULT_LIFE_MS: i64 = 8 * 3_600_000;

/// The server's Sentry integration, from its environment.
#[derive(Clone)]
pub struct Settings {
    /// `https://sentry.io`, a self-hosted Sentry, or a stand-in.
    pub url: String,
    pub client_id: String,
    pub client_secret: Secret,
    /// The integration's slug, in its install address.
    pub slug: String,
    /// Where people see issues, when not `url` (a stand-in reached over plain HTTP).
    pub link_url: Option<String>,
    /// The addresses of the data regions an organisation may live in; empty: `regions_for(url)`.
    pub regions: Vec<String>,
}

/// The regions of a Sentry at `url`: sentry.io's two (US and EU), or the address itself for a
/// self-hosted Sentry, which has one.
pub fn regions_for(url: &str) -> Vec<String> {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string));
    match host.as_deref() {
        Some("sentry.io") => vec![
            "https://us.sentry.io".to_string(),
            "https://de.sentry.io".to_string(),
        ],
        _ => vec![url.trim_end_matches('/').to_string()],
    }
}

impl std::fmt::Debug for Settings {
    /// Without the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("url", &self.url)
            .field("client_id", &self.client_id)
            .field("slug", &self.slug)
            .field("regions", &self.regions)
            .finish_non_exhaustive()
    }
}

/// A Sentry issue, as Sentry says it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub id: String,
    /// `API-1A`.
    pub short_id: String,
    pub title: String,
    /// `resolved`, `unresolved` or `ignored`.
    pub status: String,
    /// The project's slug.
    pub project: String,
}

pub struct Sentry {
    pub(crate) settings: Settings,
    client: reqwest::Client,
    vault: Arc<dyn TokenStore>,
    /// The region of each organisation, as found.
    region_of: parking_lot::Mutex<std::collections::HashMap<String, String>>,
}

/// Whether `s` is a Sentry slug (organisation or project): lower-case letters, digits, `-`, `_`.
pub fn is_slug(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Whether `s` is a Sentry issue id: digits.
pub fn is_issue_id(s: &str) -> bool {
    (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            matches!(i, 8 | 13 | 18 | 23) == (b == b'-') && (b == b'-' || b.is_ascii_hexdigit())
        })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `sent` is Sentry's signature of `body` under `secret`: the hex HMAC-SHA256 of the exact
/// bytes, compared in constant time.
pub fn signed(secret: &str, sent: &str, body: &[u8]) -> bool {
    if sent.len() != 64 {
        return false;
    }
    let Some(given) = (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(sent.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()
    else {
        return false;
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    mac.verify_slice(&given).is_ok()
}

/// The signature Sentry would send (for stand-ins and tests).
pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    hex(&mac.finalize().into_bytes())
}

/// Sentry refused the token: worth one renewal.
struct Unauthorized;

/// Renews one installation's token.
struct Renew<'a> {
    sentry: &'a Sentry,
    installation: &'a str,
}

#[async_trait]
impl Refresh for Renew<'_> {
    async fn refresh(&self, _old: &Tokens) -> Result<Tokens> {
        self.sentry.renew(self.installation).await
    }
}

impl Sentry {
    pub fn new(mut settings: Settings, vault: Arc<dyn TokenStore>) -> anyhow::Result<Self> {
        settings.url = settings.url.trim_end_matches('/').to_string();
        let parsed = url::Url::parse(&settings.url)?;
        anyhow::ensure!(
            matches!(parsed.scheme(), "https" | "http")
                && parsed.host_str().is_some()
                && parsed.path() == "/",
            "SENTRY_URL must be Sentry's address, such as https://sentry.io"
        );
        anyhow::ensure!(is_slug(&settings.slug), "SENTRY_APP_SLUG is not a slug");
        if settings.regions.is_empty() {
            settings.regions = regions_for(&settings.url);
        }
        for r in settings.regions.iter_mut() {
            *r = r.trim_end_matches('/').to_string();
            let parsed = url::Url::parse(r)?;
            anyhow::ensure!(
                matches!(parsed.scheme(), "https" | "http") && parsed.host_str().is_some(),
                "SENTRY_REGION_URLS must be addresses, such as https://de.sentry.io"
            );
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Tracklet")
            .build()?;
        Ok(Self {
            settings,
            client,
            vault,
            region_of: Default::default(),
        })
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether `sent` signs `body` (deliveries and the issue-link component).
    pub fn signs(&self, sent: &str, body: &[u8]) -> bool {
        signed(self.settings.client_secret.expose(), sent, body)
    }

    /// The page of a Sentry issue, built from the server's own address: on sentry.io the
    /// organisation's own address (`{org}.sentry.io`), which serves both regions.
    pub fn issue_url(&self, org: &str, id: &str) -> Option<String> {
        if !(is_slug(org) && is_issue_id(id)) || org.contains('_') {
            return None;
        }
        if let Some(base) = &self.settings.link_url {
            let base = base.trim_end_matches('/');
            return Some(format!("{base}/organizations/{org}/issues/{id}/"));
        }
        let host = url::Url::parse(&self.settings.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string));
        Some(match host.as_deref() {
            Some("sentry.io") => format!("https://{org}.sentry.io/issues/{id}/"),
            _ => format!("{}/organizations/{org}/issues/{id}/", self.settings.url),
        })
    }

    /// What belongs to the integration: at `Settings::url`.
    fn api(&self, method: Method, path: &str) -> RequestBuilder {
        self.at(&self.settings.url, method, path)
    }

    /// A request to the API at `base` (`Settings::url`, or a region).
    fn at(&self, base: &str, method: Method, path: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{base}/api/0{path}"))
            .header(header::ACCEPT, "application/json")
    }

    /// The region that answers for `org` with `token`, asking each region in turn.
    async fn find_region(&self, org: &str, token: &Secret) -> Result<Option<String>> {
        let path = format!("/organizations/{org}/");
        let mut unavailable = None;
        for region in &self.settings.regions {
            let asked = self
                .send(
                    self.at(region, Method::GET, &path)
                        .bearer_auth(token.expose()),
                )
                .await;
            match asked {
                Ok((v, _)) if v["slug"].as_str() == Some(org) => return Ok(Some(region.clone())),
                // Another region's, or not this token's: the next one is asked.
                Ok(_) | Err(Ok(Unauthorized)) | Err(Err(ConnectorError::NotFound)) => {}
                Err(Err(ConnectorError::Invalid(_))) => {}
                Err(Err(e)) => unavailable = Some(e),
            }
        }
        match unavailable {
            Some(e) => Err(e),
            None => Ok(None),
        }
    }

    /// The organisation of `c` and the region it lives in, found once and remembered.
    async fn place(&self, c: &ConnectionRef) -> Result<(String, String)> {
        let org = c.account.clone().filter(|o| is_slug(o)).ok_or_else(|| {
            ConnectorError::Invalid("the connection names no organisation".into())
        })?;
        if let Some(region) = self.region_of.lock().get(&org).cloned() {
            return Ok((org, region));
        }
        let renew = Renew {
            sentry: self,
            installation: &c.external_id,
        };
        let mut held = self.vault.read(c).await?;
        if held.tokens.ending(now_ms(), MARGIN_MS) {
            held = self.vault.refresh(c, held.generation, &renew).await?;
        }
        let region = self
            .find_region(&org, &held.tokens.access)
            .await?
            .ok_or(ConnectorError::NotFound)?;
        self.region_of.lock().insert(org.clone(), region.clone());
        Ok((org, region))
    }

    async fn send(
        &self,
        request: RequestBuilder,
    ) -> std::result::Result<
        (Value, Option<String>),
        std::result::Result<Unauthorized, ConnectorError>,
    > {
        let fail = |e| Err(Err(e));
        let mut response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                return fail(ConnectorError::Unavailable(format!(
                    "Sentry: {}",
                    e.without_url()
                )));
            }
        };
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            let wait = response
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok()?.trim().parse().ok())
                .unwrap_or(60u64)
                .min(3600);
            return fail(ConnectorError::RateLimited(Duration::from_secs(wait)));
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(Ok(Unauthorized));
        }
        let next = response
            .headers()
            .get(header::LINK)
            .and_then(|v| v.to_str().ok())
            .and_then(next_cursor);
        let mut body = vec![];
        loop {
            match response.chunk().await {
                Ok(Some(c)) if body.len() + c.len() > MAX_BODY => {
                    return fail(ConnectorError::Invalid(
                        "Sentry's answer is too large".into(),
                    ));
                }
                Ok(Some(c)) => body.extend_from_slice(&c),
                Ok(None) => break,
                Err(e) => {
                    return fail(ConnectorError::Unavailable(format!(
                        "Sentry: {}",
                        e.without_url()
                    )));
                }
            }
        }
        if status.is_success() {
            let value = if body.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice(&body).map_err(|_| {
                    Err(ConnectorError::Invalid(
                        "Sentry did not answer in JSON".into(),
                    ))
                })?
            };
            return Ok((value, next));
        }
        fail(match status {
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND | StatusCode::GONE => {
                ConnectorError::NotFound
            }
            s if s.is_server_error() => ConnectorError::Unavailable(format!("Sentry answered {s}")),
            s => ConnectorError::Invalid(format!("Sentry answered {s}")),
        })
    }

    /// Send what `build` makes with the installation's token.
    async fn as_installation(
        &self,
        c: &ConnectionRef,
        build: impl Fn() -> RequestBuilder,
    ) -> Result<(Value, Option<String>)> {
        if !is_uuid(&c.external_id) {
            return Err(ConnectorError::Invalid("not a Sentry installation".into()));
        }
        let renew = Renew {
            sentry: self,
            installation: &c.external_id,
        };
        let mut held = self.vault.read(c).await?;
        if held.tokens.ending(now_ms(), MARGIN_MS) {
            held = self.vault.refresh(c, held.generation, &renew).await?;
        }
        match self
            .send(build().bearer_auth(held.tokens.access.expose()))
            .await
        {
            Ok(a) => return Ok(a),
            Err(Err(e)) => return Err(e),
            Err(Ok(Unauthorized)) => {}
        }
        let held = self.vault.refresh(c, held.generation, &renew).await?;
        match self
            .send(build().bearer_auth(held.tokens.access.expose()))
            .await
        {
            Ok(a) => Ok(a),
            Err(Err(e)) => Err(e),
            Err(Ok(Unauthorized)) => Err(ConnectorError::Revoked),
        }
    }

    /// The tokens Sentry answers at its authorizations address.
    async fn authorize(&self, installation: &str, request: RequestBuilder) -> Result<Tokens> {
        let _ = installation;
        let answer = match self.send(request).await {
            Ok((a, _)) => a,
            Err(Ok(Unauthorized)) | Err(Err(ConnectorError::NotFound)) => {
                return Err(ConnectorError::Revoked);
            }
            Err(Err(ConnectorError::Invalid(_))) => return Err(ConnectorError::Revoked),
            Err(Err(e)) => return Err(e),
        };
        let token = answer["token"]
            .as_str()
            .filter(|t| !t.is_empty() && t.len() <= 512)
            .ok_or_else(|| ConnectorError::Invalid("Sentry sent no token".into()))?;
        Ok(Tokens {
            access: Secret::new(token),
            refresh: None,
            // Counted on the server's clock, as Sentry's own date may be another's.
            expires_at_ms: Some(now_ms() + DEFAULT_LIFE_MS),
        })
    }

    fn authorizations(&self, installation: &str) -> RequestBuilder {
        self.api(
            Method::POST,
            &format!("/sentry-app-installations/{installation}/authorizations/"),
        )
    }

    /// A new token for `installation`, asked with a short JSON Web Token signed by the secret.
    async fn renew(&self, installation: &str) -> Result<Tokens> {
        let jwt = self.assertion();
        let request = self
            .authorizations(installation)
            .bearer_auth(jwt.expose())
            .json(&json!({ "grant_type": "urn:sentry:params:oauth:grant-type:jwt-bearer" }));
        self.authorize(installation, request).await
    }

    /// HS256, `iss` and `sub` the client id, one minute, a random `jti`.
    fn assertion(&self) -> Secret {
        let now = now_ms() / 1000;
        let mut jti = [0u8; 16];
        aws_lc_rs::rand::fill(&mut jti).expect("the system's random source");
        let head = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
        let claims = json!({
            "iss": self.settings.client_id, "sub": self.settings.client_id,
            "iat": now, "exp": now + 60, "jti": hex(&jti),
        });
        let body = URL_SAFE_NO_PAD.encode(claims.to_string());
        let mut mac =
            Hmac::<Sha256>::new_from_slice(self.settings.client_secret.expose().as_bytes())
                .expect("any key length");
        mac.update(format!("{head}.{body}").as_bytes());
        let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        Secret::new(format!("{head}.{body}.{sig}"))
    }

    /// What Sentry says of issue `id` of the organisation of `c` now.
    pub async fn issue(&self, c: &ConnectionRef, id: &str) -> Result<Issue> {
        if !is_issue_id(id) {
            return Err(ConnectorError::NotFound);
        }
        let (org, region) = self.place(c).await?;
        let path = format!("/organizations/{org}/issues/{id}/");
        let (v, _) = self
            .as_installation(c, || self.at(&region, Method::GET, &path))
            .await?;
        let text = |k: &str, max: usize| -> String {
            v[k].as_str()
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(max)
                .collect()
        };
        let project = v["project"]["slug"].as_str().filter(|p| is_slug(p));
        let status = v["status"]
            .as_str()
            .filter(|s| matches!(*s, "resolved" | "unresolved" | "ignored"));
        match (project, status) {
            (Some(project), Some(status)) => Ok(Issue {
                id: id.to_string(),
                short_id: text("shortId", 64),
                title: text("title", 300),
                status: status.to_string(),
                project: project.to_string(),
            }),
            _ => Err(ConnectorError::Invalid(
                "Sentry's issue is not as expected".into(),
            )),
        }
    }

    /// Set the status of issue `id`: `resolved` or `unresolved`.
    pub async fn set_status(&self, c: &ConnectionRef, id: &str, status: &str) -> Result<()> {
        if !is_issue_id(id) || !matches!(status, "resolved" | "unresolved") {
            return Err(ConnectorError::Invalid("not a status Tracklet sets".into()));
        }
        let (org, region) = self.place(c).await?;
        let path = format!("/organizations/{org}/issues/{id}/");
        let body = json!({ "status": status });
        self.as_installation(c, || self.at(&region, Method::PUT, &path).json(&body))
            .await
            .map(|_| ())
    }

    /// Tell Sentry that issue `id` has a Tracklet issue: `web_url`, shown as `project#identifier`
    /// (`TRK#12`) in the issue's External Issues. Needed only where Sentry did not ask for the
    /// issue itself (an alert, TRK-191): its issue-link component keeps what Tracklet answered.
    /// Asked first at Sentry's own address, where its documentation puts this call (as for the
    /// installation's authorizations); only when that says not found, at the organisation's
    /// region (TRK-261: the region alone answered not found in production).
    pub async fn link_external(
        &self,
        c: &ConnectionRef,
        id: &str,
        web_url: &str,
        project: &str,
        identifier: &str,
    ) -> Result<()> {
        let number: u64 = id
            .parse()
            .ok()
            .filter(|_| is_issue_id(id))
            .ok_or(ConnectorError::NotFound)?;
        let path = format!(
            "/sentry-app-installations/{}/external-issues/",
            c.external_id
        );
        let body = json!({
            "issueId": number, "webUrl": web_url, "project": project, "identifier": identifier,
        });
        match self.tell(c, &self.settings.url, &path, &body).await {
            Err(ConnectorError::NotFound) => {
                let (_, region) = self.place(c).await?;
                if region == self.settings.url {
                    return Err(ConnectorError::NotFound);
                }
                self.tell(c, &region, &path, &body).await
            }
            other => other,
        }
    }

    /// One call that tells an external issue, at `base`.
    async fn tell(&self, c: &ConnectionRef, base: &str, path: &str, body: &Value) -> Result<()> {
        self.as_installation(c, || self.at(base, Method::POST, path).json(body))
            .await
            .map(|_| ())
    }

    /// The organisation's projects, by slug.
    async fn projects(&self, c: &ConnectionRef) -> Result<Vec<String>> {
        let (org, region) = self.place(c).await?;
        let mut found = vec![];
        let mut cursor: Option<String> = None;
        for _ in 0..PROJECT_PAGES {
            let path = match &cursor {
                Some(at) => format!("/organizations/{org}/projects/?cursor={at}"),
                None => format!("/organizations/{org}/projects/"),
            };
            let (v, next) = self
                .as_installation(c, || self.at(&region, Method::GET, &path))
                .await?;
            for p in v.as_array().into_iter().flatten() {
                if let Some(slug) = p["slug"].as_str().filter(|s| is_slug(s)) {
                    found.push(slug.to_string());
                }
            }
            match next {
                Some(n) => cursor = Some(n),
                None => break,
            }
        }
        found.sort();
        found.dedup();
        Ok(found)
    }
}

/// The cursor of the next page in Sentry's `Link` header, when it says there are results.
fn next_cursor(link: &str) -> Option<String> {
    link.split(',').find_map(|part| {
        let part = part.trim();
        if !part.contains(r#"rel="next""#) || !part.contains(r#"results="true""#) {
            return None;
        }
        let at = part.split("cursor=\"").nth(1)?.split('"').next()?;
        at.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b':' || b == b'-')
            .then(|| at.to_string())
            .filter(|a| !a.is_empty() && a.len() <= 64)
    })
}

#[async_trait]
impl Connect for Sentry {
    /// Sentry's install page for the integration; `state` comes back with the browser.
    fn begin_connect(&self, state: &str, _verifier: &str) -> Result<String> {
        let s = &self.settings;
        let url = url::Url::parse_with_params(
            &format!("{}/sentry-apps/{}/external-install/", s.url, s.slug),
            [("state", state)],
        )
        .map_err(|e| ConnectorError::Invalid(format!("Sentry's address: {e}")))?;
        Ok(url.into())
    }

    /// `code`, `installationId` and `orgSlug`: the installation and organisation are kept as one
    /// claim, `{uuid}/{org}`, checked in `finish_connect`.
    fn read_return(&self, query: &BTreeMap<String, String>) -> Returned {
        let get = |k: &str| query.get(k).cloned().unwrap_or_default();
        Returned::Back(ConnectReturn {
            code: get("code"),
            claimed_id: format!("{}/{}", get("installationId"), get("orgSlug")),
            ..Default::default()
        })
    }

    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected> {
        let refused = || ConnectorError::Refused("Sentry did not accept the install".into());
        let (installation, org) = back.claimed_id.split_once('/').ok_or_else(refused)?;
        if !is_uuid(installation) || !is_slug(org) || back.code.is_empty() || back.code.len() > 512
        {
            return Err(refused());
        }
        let s = &self.settings;
        let request = self.authorizations(installation).json(&json!({
            "grant_type": "authorization_code",
            "code": back.code,
            "client_id": s.client_id,
            "client_secret": s.client_secret.expose(),
        }));
        // That the code is taken for this installation is what proves the installation.
        let tokens = match self.authorize(installation, request).await {
            Ok(t) => t,
            Err(ConnectorError::Revoked | ConnectorError::Invalid(_)) => return Err(refused()),
            Err(e) => return Err(e),
        };
        // The organisation the browser named must be the one the token reaches, in its region.
        match self.find_region(org, &tokens.access).await {
            Ok(Some(region)) => {
                self.region_of.lock().insert(org.to_string(), region);
            }
            Ok(None) => return Err(refused()),
            Err(e) => return Err(e),
        }
        Ok(Connected {
            connection: ConnectionRef::new(Provider::Sentry, installation).account(org),
            account: org.to_string(),
            tokens: Some(tokens),
        })
    }

    /// Verify Install: only an installation Tracklet kept is marked installed.
    async fn confirm(&self, c: &ConnectionRef) -> Result<()> {
        let path = format!("/sentry-app-installations/{}/", c.external_id);
        let body = json!({ "status": "installed" });
        self.as_installation(c, || self.api(Method::PUT, &path).json(&body))
            .await
            .map(|_| ())
    }

    /// Asked to remove the installation (not documented by Sentry), best effort.
    async fn disconnect(&self, c: &ConnectionRef) -> Result<()> {
        let path = format!("/sentry-app-installations/{}/", c.external_id);
        if let Err(e) = self
            .as_installation(c, || self.api(Method::DELETE, &path))
            .await
        {
            tracing::warn!(error = %e, "Sentry could not remove the installation");
        }
        Ok(())
    }
}

#[async_trait]
impl SyncSource for Sentry {
    /// The organisation's projects.
    async fn streams(&self, c: &ConnectionRef) -> Result<Vec<Stream>> {
        Ok(self.projects(c).await?.into_iter().map(Stream).collect())
    }

    /// Nothing is read from a project: deliveries say what changed.
    async fn check(&self, _c: &ConnectionRef, _s: &Stream, _at: &Cursor) -> Result<Check> {
        Ok(Check {
            changed: false,
            tag: Some("listed".into()),
        })
    }

    async fn changes(&self, _c: &ConnectionRef, _s: &Stream, at: &Cursor) -> Result<Page> {
        Ok(Page {
            items: vec![],
            next: at.clone(),
            truncated: false,
        })
    }

    async fn item(&self, _c: &ConnectionRef, _s: &Stream, _n: i64) -> Result<Value> {
        Err(ConnectorError::NotFound)
    }
}

impl Webhook for Sentry {
    fn signature_header(&self) -> &'static str {
        "sentry-hook-signature"
    }

    fn kind_header(&self) -> &'static str {
        "sentry-hook-resource"
    }

    fn verify_webhook(&self, kind: &str, signature: &str, body: &[u8]) -> Result<ConnectorEvent> {
        if !self.signs(signature, body) {
            return Err(ConnectorError::Refused(
                "the signature does not match".into(),
            ));
        }
        let v: Value = serde_json::from_slice(body)
            .map_err(|_| ConnectorError::Invalid("the delivery is not JSON".into()))?;
        let installation = v["installation"]["uuid"]
            .as_str()
            .filter(|u| is_uuid(u))
            .map(str::to_string);
        let action = v["action"]
            .as_str()
            .filter(|a| is_slug(a))
            .map(str::to_string);
        let kind = if is_slug(kind) { kind } else { "unknown" };
        Ok(ConnectorEvent {
            kind: kind.to_string(),
            action,
            external_id: installation,
            local_id: None,
        })
    }

    fn meaning(&self, event: &ConnectorEvent) -> Meaning {
        match (event.kind.as_str(), event.action.as_deref()) {
            ("installation", Some("deleted")) => Meaning::Revoke,
            ("issue", Some("resolved" | "unresolved" | "ignored")) => Meaning::Store,
            // An issue alert whose rule has the "Create a Tracklet issue" action (TRK-191).
            // Metric alerts name no Sentry issue: not taken.
            ("event_alert", Some("triggered")) => Meaning::Store,
            _ => Meaning::Ignore,
        }
    }
}

/// The connector, registered with what it has: connecting, listing projects, and its webhook.
/// Statuses are written by the server through `set_status`, not as `Write` operations.
pub fn registered(sentry: Sentry) -> Registered {
    let me = Arc::new(sentry);
    let mut r = Registered::bare(description());
    r.connect = Some(me.clone());
    r.sync = Some(me.clone());
    r.webhook = Some(me);
    r
}

/// What Sentry is, for the screens and the server.
pub fn description() -> Description {
    Description {
        id: Provider::Sentry,
        name: "Sentry",
        summary: "Create or link Tracklet issues from Sentry issues. Done in Tracklet resolves them \
                  in Sentry; an issue created from Sentry follows it when Sentry resolves or \
                  reopens it. Teams choose which Sentry projects may reach them.",
        sign_in: SignIn::Oauth,
        abilities: vec![],
        events: vec!["issue", "installation", "event_alert"],
        resources: Some(Resources {
            one: "project",
            many: "projects",
            url: None,
            per_team: true,
            default_all: false,
        }),
        settings: vec![
            "SENTRY_CLIENT_ID",
            "SENTRY_CLIENT_SECRET",
            "SENTRY_APP_SLUG",
            "TOKEN_VAULT_KEYS_FILE",
        ],
        link_hosts: vec!["sentry.io"],
        page: None,
        webhook_path: Some("/webhooks/connectors/sentry"),
        personal_grant: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_cover_the_exact_body() {
        let sig = sign("secret", b"{\"a\":1}");
        assert!(signed("secret", &sig, b"{\"a\":1}"));
        assert!(!signed("secret", &sig, b"{\"a\": 1}"));
        assert!(!signed("other", &sig, b"{\"a\":1}"));
        assert!(!signed("secret", "zz", b"{\"a\":1}"));
    }

    #[test]
    fn ids_and_cursors_are_checked() {
        assert!(is_uuid("7d1c0a4e-41a2-4d22-9c6f-2a9d8a0e1b3c"));
        assert!(!is_uuid("7d1c0a4e/41a2-4d22-9c6f-2a9d8a0e1b3c"));
        assert!(is_slug("acme-web") && !is_slug("Acme") && !is_slug("a/b"));
        assert_eq!(
            regions_for("https://sentry.io"),
            ["https://us.sentry.io", "https://de.sentry.io"]
        );
        assert_eq!(
            regions_for("https://sentry.acme.test/"),
            ["https://sentry.acme.test"]
        );
        assert!(is_issue_id("12345") && !is_issue_id("12a"));
        let link = r#"<https://sentry.io/api/0/projects/?cursor=0:0:1>; rel="previous"; results="false"; cursor="0:0:1", <https://sentry.io/api/0/projects/?cursor=0:100:0>; rel="next"; results="true"; cursor="0:100:0""#;
        assert_eq!(next_cursor(link).as_deref(), Some("0:100:0"));
        assert_eq!(
            next_cursor(&link.replace(r#"results="true""#, r#"results="false""#)),
            None
        );
    }
}
