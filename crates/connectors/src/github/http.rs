//! One request to GitHub and what its answer means.
//!
//! Owns: `request`, `send`, `as_installation`, `Answer`. A rate limit says how long to wait; a
//! refused installation token is made again once.
//! Not allowed: following GitHub's instructions beyond status, rate headers and JSON.
use super::GitHubApp;
use crate::*;
use reqwest::{Method, RequestBuilder, StatusCode, header};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Longest answer read.
const MAX_BODY: usize = 16 << 20;
/// What to wait when GitHub limits without saying for how long.
const DEFAULT_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

#[derive(Debug)]
pub(crate) struct Answer {
    pub status: StatusCode,
    pub tag: Option<String>,
    body: Vec<u8>,
}

impl Answer {
    pub(crate) fn json(&self) -> Result<serde_json::Value> {
        serde_json::from_slice(&self.body)
            .map_err(|_| ConnectorError::Invalid("GitHub did not answer in JSON".into()))
    }
}

fn header_number(headers: &header::HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

/// How long a limited caller must wait, from the answer's headers.
fn wait(headers: &header::HeaderMap) -> Option<Duration> {
    if let Some(seconds) = header_number(headers, "retry-after") {
        return Some(Duration::from_secs(seconds));
    }
    if header_number(headers, "x-ratelimit-remaining") != Some(0) {
        return None;
    }
    let reset = header_number(headers, "x-ratelimit-reset")?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(Duration::from_secs(reset.saturating_sub(now) + 1))
}

impl GitHubApp {
    pub(crate) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{}{path}", self.settings.api_url))
            .header(header::ACCEPT, "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28")
    }

    /// Success and `304 Not Modified` answer; everything else is an error that says what to do.
    pub(crate) async fn send(&self, request: RequestBuilder) -> Result<Answer> {
        let mut response = request
            .send()
            .await
            .map_err(|e| ConnectorError::Unavailable(format!("GitHub: {}", e.without_url())))?;
        let status = response.status();
        let headers = response.headers().clone();
        if status == StatusCode::FORBIDDEN || status == StatusCode::TOO_MANY_REQUESTS {
            if let Some(wait) = wait(&headers) {
                return Err(ConnectorError::RateLimited(wait.min(LONGEST_WAIT)));
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                return Err(ConnectorError::RateLimited(DEFAULT_WAIT));
            }
        }
        let mut body = vec![];
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| ConnectorError::Unavailable(format!("GitHub: {}", e.without_url())))?
        {
            if body.len() + chunk.len() > MAX_BODY {
                return Err(ConnectorError::Invalid(
                    "GitHub's answer is too large".into(),
                ));
            }
            body.extend_from_slice(&chunk);
        }
        if status.is_success() || status == StatusCode::NOT_MODIFIED {
            let tag = headers
                .get(header::ETAG)
                .and_then(|t| t.to_str().ok())
                .map(str::to_string);
            return Ok(Answer { status, tag, body });
        }
        // A secondary limit answers 403 with only words to say so.
        let words = String::from_utf8_lossy(&body).to_ascii_lowercase();
        Err(match status {
            StatusCode::FORBIDDEN if words.contains("rate limit") => {
                ConnectorError::RateLimited(DEFAULT_WAIT)
            }
            StatusCode::UNAUTHORIZED => ConnectorError::Refused("GitHub refused the token".into()),
            StatusCode::FORBIDDEN => ConnectorError::Refused("GitHub does not allow this".into()),
            StatusCode::NOT_FOUND | StatusCode::GONE => ConnectorError::NotFound,
            s if s.is_server_error() || s == StatusCode::REQUEST_TIMEOUT => {
                ConnectorError::Unavailable(format!("GitHub answered {s}"))
            }
            s => ConnectorError::Invalid(format!("GitHub answered {s}")),
        })
    }

    /// Send what `build` makes with a token of the installation.
    pub(crate) async fn as_installation(
        &self,
        c: &ConnectionRef,
        build: impl Fn() -> RequestBuilder,
    ) -> Result<Answer> {
        let token = self.installation_token(c).await?;
        match self.send(build().bearer_auth(token)).await {
            // The token may have been withdrawn early: one more, made now.
            Err(ConnectorError::Refused(_)) => {
                self.forget_token(c);
                let token = self.installation_token(c).await?;
                self.send(build().bearer_auth(token)).await
            }
            other => other,
        }
    }
}
