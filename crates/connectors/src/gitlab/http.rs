//! One request to GitLab and what its answer means, with the connection's tokens from the vault:
//! refreshed shortly before they end, and once more when GitLab refuses one early.
//!
//! Owns: `api`, `send`, `as_connection`, `Answer`. A 401 that outlives a refresh ends the
//! connection (`Revoked`), and so does the first 401 of a personal access token, which has
//! nothing to refresh; a 403 or 404 is about one thing (`NotFound`, skipped).
//! Not allowed: copying an answer's body into an error, following a redirect.
use super::GitLab;
use crate::*;
use reqwest::{Method, RequestBuilder, StatusCode, header};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Longest answer read.
const MAX_BODY: usize = 16 << 20;
const DEFAULT_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);
/// Tokens are refreshed this long before they end.
pub(crate) const MARGIN_MS: i64 = 5 * 60 * 1000;

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

#[derive(Debug)]
pub(crate) struct Answer {
    pub next_page: bool,
    pub(crate) body: Vec<u8>,
}

impl Answer {
    pub(crate) fn json(&self) -> Result<serde_json::Value> {
        serde_json::from_slice(&self.body)
            .map_err(|_| ConnectorError::Invalid("GitLab did not answer in JSON".into()))
    }
}

/// GitLab says it refused the token: worth one refresh.
pub(crate) struct Unauthorized;

fn header_number(headers: &header::HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

fn wait(headers: &header::HeaderMap) -> Duration {
    if let Some(seconds) = header_number(headers, "retry-after") {
        return Duration::from_secs(seconds).min(LONGEST_WAIT);
    }
    let now = (now_ms() / 1000) as u64;
    header_number(headers, "ratelimit-reset")
        .map(|reset| Duration::from_secs(reset.saturating_sub(now) + 1).min(LONGEST_WAIT))
        .unwrap_or(DEFAULT_WAIT)
}

/// Percent-encode a project path for `/projects/:id` (slashes too).
pub(crate) fn encode(path: &str) -> String {
    path.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

impl GitLab {
    /// A request to the REST API (`/api/v4{path}`).
    pub(crate) fn api(&self, method: Method, path: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{}/api/v4{path}", self.settings.url))
            .header(header::ACCEPT, "application/json")
    }

    /// Success answers; everything else is an error that says what to do. `Err(Ok(..))` is a
    /// refused token.
    pub(crate) async fn send(
        &self,
        request: RequestBuilder,
    ) -> std::result::Result<Answer, std::result::Result<Unauthorized, ConnectorError>> {
        let fail = |e: ConnectorError| Err(Err(e));
        let mut response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                return fail(ConnectorError::Unavailable(format!(
                    "GitLab: {}",
                    e.without_url()
                )));
            }
        };
        let status = response.status();
        let headers = response.headers().clone();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return fail(ConnectorError::RateLimited(wait(&headers)));
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(Ok(Unauthorized));
        }
        let mut body = vec![];
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if body.len() + chunk.len() > MAX_BODY {
                        return fail(ConnectorError::Invalid(
                            "GitLab's answer is too large".into(),
                        ));
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(e) => {
                    return fail(ConnectorError::Unavailable(format!(
                        "GitLab: {}",
                        e.without_url()
                    )));
                }
            }
        }
        if status.is_success() {
            let next_page = headers
                .get("x-next-page")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| !v.trim().is_empty());
            return Ok(Answer { next_page, body });
        }
        fail(match status {
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND | StatusCode::GONE => {
                ConnectorError::NotFound
            }
            s if s.is_server_error() || s == StatusCode::REQUEST_TIMEOUT => {
                ConnectorError::Unavailable(format!("GitLab answered {s}"))
            }
            s => ConnectorError::Invalid(format!("GitLab answered {s}")),
        })
    }

    /// `request`, sent to the instance of `c` instead of `Settings::url` when it is another.
    fn to_instance_of(&self, c: &ConnectionRef, request: RequestBuilder) -> Result<RequestBuilder> {
        let base = self.base_of(c);
        if base == self.settings.url {
            return Ok(request);
        }
        let (client, built) = request.build_split();
        let mut built =
            built.map_err(|e| ConnectorError::Invalid(format!("GitLab: {}", e.without_url())))?;
        let rest = built.url().as_str()[self.settings.url.len()..].to_string();
        *built.url_mut() = url::Url::parse(&format!("{base}{rest}"))
            .map_err(|e| ConnectorError::Invalid(format!("GitLab's address: {e}")))?;
        Ok(RequestBuilder::from_parts(client, built))
    }

    /// Send what `build` makes with the connection's access token, to the connection's instance.
    pub(crate) async fn as_connection(
        &self,
        c: &ConnectionRef,
        build: impl Fn() -> RequestBuilder,
    ) -> Result<Answer> {
        self.local_of(c)?;
        let build = || self.to_instance_of(c, build());
        let mut held = self.vault.read(c).await?;
        if super::auth::personal(&held.tokens) {
            // A token handed over is never refreshed: refused means expired or revoked.
            return match self
                .send(build()?.bearer_auth(held.tokens.access.expose()))
                .await
            {
                Ok(answer) => Ok(answer),
                Err(Err(e)) => Err(e),
                Err(Ok(Unauthorized)) => Err(ConnectorError::Revoked),
            };
        }
        if held.tokens.ending(now_ms(), MARGIN_MS) {
            held = self.vault.refresh(c, held.generation, self).await?;
        }
        let first = build()?.bearer_auth(held.tokens.access.expose());
        match self.send(first).await {
            Ok(answer) => return Ok(answer),
            Err(Err(e)) => return Err(e),
            Err(Ok(Unauthorized)) => {}
        }
        // Refused early: one refresh, then it is over.
        let held = self.vault.refresh(c, held.generation, self).await?;
        match self
            .send(build()?.bearer_auth(held.tokens.access.expose()))
            .await
        {
            Ok(answer) => Ok(answer),
            Err(Err(e)) => Err(e),
            Err(Ok(Unauthorized)) => Err(ConnectorError::Revoked),
        }
    }
}
