//! Signing in to GitLab: the authorization address with PKCE, the code exchanged for tokens, who
//! the tokens belong to, refreshing them, and revoking them. Or, without an application at
//! GitLab, a read-only personal access token a person made and handed over (`token_sign_in`).
//!
//! Owns: `authorize_url`, `sign_in`, `token_sign_in`, `personal`, the `Refresh` of
//! `GitLab`, `revoke`.
//! Not allowed: keeping a token (the vault does), or reading GitLab's words into an error.
use super::GitLab;
use super::http::{Unauthorized, now_ms};
use crate::*;
use async_trait::async_trait;
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::{Method, StatusCode};
use serde::Deserialize;

/// What GitLab grants: creating project hooks needs the whole API.
const SCOPE: &str = "api";
/// When GitLab does not say how long a token lives.
const DEFAULT_LIFE_SECS: i64 = 7200;

/// Scopes a handed-over token may have: reading only. GitLab names them in
/// `/personal_access_tokens/self`.
const READ_SCOPES: [&str; 3] = ["read_api", "read_user", "read_repository"];
/// The scope a handed-over token needs to read projects and merge requests.
const NEEDED_SCOPE: &str = "read_api";

/// Whether `tokens` are a personal access token handed over rather than OAuth's: GitLab always
/// gives OAuth a refresh token, and a personal token has none.
pub(crate) fn personal(tokens: &Tokens) -> bool {
    tokens.refresh.is_none()
}

/// Midnight UTC ending `date` (`YYYY-MM-DD`), when GitLab says a token stops working.
fn end_of_day_ms(date: &str) -> Option<i64> {
    let d = days_from_civil(date)?;
    Some((d + 1) * 86_400_000)
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date (proleptic Gregorian).
fn days_from_civil(date: &str) -> Option<i64> {
    let mut parts = date.splitn(3, '-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1970..=9999).contains(&y) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The challenge of a PKCE verifier (S256).
pub(crate) fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()))
}

pub(crate) fn authorize_url(s: &super::Settings, state: &str, verifier: &str) -> Result<String> {
    if verifier.len() < 43 {
        return Err(ConnectorError::Invalid(
            "a PKCE verifier is too short".into(),
        ));
    }
    let base = format!("{}/oauth/authorize", s.url);
    let url = url::Url::parse_with_params(
        &base,
        [
            ("client_id", s.client_id.as_str()),
            ("redirect_uri", s.callback.as_str()),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("state", state),
            ("code_challenge", &challenge(verifier)),
            ("code_challenge_method", "S256"),
        ],
    )
    .map_err(|e| ConnectorError::Invalid(format!("GitLab's address: {e}")))?;
    Ok(url.into())
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: Secret,
    token_type: String,
    refresh_token: Option<Secret>,
    expires_in: Option<i64>,
}

#[derive(Deserialize)]
struct ErrorAnswer {
    error: Option<String>,
}

impl TokenAnswer {
    fn tokens(self) -> Result<Tokens> {
        if !self.token_type.eq_ignore_ascii_case("bearer") || self.access_token.is_empty() {
            return Err(ConnectorError::Invalid(
                "GitLab sent no bearer token".into(),
            ));
        }
        let life = self
            .expires_in
            .unwrap_or(DEFAULT_LIFE_SECS)
            .clamp(60, 30 * 86_400);
        Ok(Tokens {
            access: self.access_token,
            refresh: self.refresh_token.filter(|r| !r.is_empty()),
            expires_at_ms: Some(now_ms() + life * 1000),
        })
    }
}

impl GitLab {
    /// `POST /oauth/token` with `form` and the application's own credentials.
    async fn token(&self, form: &[(&str, &str)]) -> Result<Tokens> {
        let s = &self.settings;
        let mut all: Vec<(&str, &str)> = vec![
            ("client_id", s.client_id.as_str()),
            ("client_secret", s.client_secret.expose()),
            ("redirect_uri", s.callback.as_str()),
        ];
        all.extend_from_slice(form);
        let request = self
            .client
            .post(format!("{}/oauth/token", s.url))
            .header("accept", "application/json")
            .form(&all);
        let response = request
            .send()
            .await
            .map_err(|e| ConnectorError::Unavailable(format!("GitLab: {}", e.without_url())))?;
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ConnectorError::RateLimited(std::time::Duration::from_secs(
                60,
            )));
        }
        if status.is_server_error() {
            return Err(ConnectorError::Unavailable(format!(
                "GitLab answered {status}"
            )));
        }
        let body = response
            .bytes()
            .await
            .map_err(|e| ConnectorError::Unavailable(format!("GitLab: {}", e.without_url())))?;
        if body.len() > 64 * 1024 {
            return Err(ConnectorError::Invalid(
                "GitLab's answer is too large".into(),
            ));
        }
        if grant_gone(status, &body) {
            return Err(ConnectorError::Revoked);
        }
        if !status.is_success() {
            // A misconfigured application, not a withdrawn grant.
            return Err(ConnectorError::Invalid(format!("GitLab answered {status}")));
        }
        let read: TokenAnswer = serde_json::from_slice(&body)
            .map_err(|_| ConnectorError::Invalid("GitLab sent no token".into()))?;
        read.tokens()
    }

    /// The code exchanged, and the account it signs in as.
    pub(crate) async fn sign_in(&self, back: &ConnectReturn) -> Result<Connected> {
        let refused = || ConnectorError::Refused("GitLab did not accept the sign-in code".into());
        if back.code.is_empty() || back.code.len() > 512 || back.verifier.is_empty() {
            return Err(refused());
        }
        let tokens = match self
            .token(&[
                ("grant_type", "authorization_code"),
                ("code", back.code.as_str()),
                ("code_verifier", back.verifier.as_str()),
            ])
            .await
        {
            Ok(t) => t,
            Err(ConnectorError::Revoked | ConnectorError::Refused(_)) => return Err(refused()),
            Err(ConnectorError::Invalid(_)) => return Err(refused()),
            Err(e) => return Err(e),
        };
        let request = self
            .api(Method::GET, "/user")
            .bearer_auth(tokens.access.expose());
        let me = match self.send(request).await {
            Ok(a) => a.json()?,
            Err(Ok(Unauthorized)) => return Err(refused()),
            Err(Err(e)) => return Err(e),
        };
        let id = me["id"]
            .as_u64()
            .ok_or_else(|| ConnectorError::Invalid("GitLab named no user".into()))?;
        let account: String = me["username"]
            .as_str()
            .unwrap_or("GitLab")
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect();
        Ok(Connected {
            connection: ConnectionRef::new(Provider::Gitlab, format!("{}:{id}", self.host)),
            account,
            tokens: Some(tokens),
        })
    }

    /// A personal access token a person made at GitLab, checked: who it is, that it may only
    /// read (`read_api`, nothing that writes), and when it ends. Nothing is written at GitLab.
    pub(crate) async fn token_sign_in(&self, token: &str) -> Result<Connected> {
        let refused = |why: &str| ConnectorError::Refused(why.into());
        let token = token.trim();
        if token.is_empty() || token.len() > 256 || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refused("this is not a GitLab access token"));
        }
        let ask = |path: &str| {
            self.client
                .get(format!("{}/api/v4{path}", self.token_base))
                .header(reqwest::header::ACCEPT, "application/json")
                .bearer_auth(token)
        };
        let me = match self.send(ask("/user")).await {
            Ok(a) => a.json()?,
            Err(Ok(Unauthorized)) => {
                return Err(refused(
                    "GitLab did not accept this token: it may be wrong, expired or revoked",
                ));
            }
            Err(Err(e)) => return Err(e),
        };
        let about = match self.send(ask("/personal_access_tokens/self")).await {
            Ok(a) => a.json()?,
            Err(Ok(Unauthorized)) => {
                return Err(refused("GitLab did not accept this token"));
            }
            Err(Err(ConnectorError::NotFound)) => {
                return Err(refused(
                    "GitLab did not describe this token: give a personal access token",
                ));
            }
            Err(Err(e)) => return Err(e),
        };
        let scopes: Vec<&str> = about["scopes"]
            .as_array()
            .map(|s| s.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        if let Some(extra) = scopes.iter().find(|s| !READ_SCOPES.contains(s)) {
            return Err(ConnectorError::Refused(format!(
                "the token may do more than read ({extra}): make one with read_api only"
            )));
        }
        if !scopes.contains(&NEEDED_SCOPE) {
            return Err(refused("the token needs the read_api scope"));
        }
        if about["active"].as_bool() == Some(false) || about["revoked"].as_bool() == Some(true) {
            return Err(refused("this token is revoked or expired"));
        }
        let expires_at_ms = about["expires_at"].as_str().and_then(end_of_day_ms);
        if expires_at_ms.is_some_and(|at| at <= now_ms()) {
            return Err(refused("this token is expired"));
        }
        let id = me["id"]
            .as_u64()
            .ok_or_else(|| ConnectorError::Invalid("GitLab named no user".into()))?;
        let account: String = me["username"]
            .as_str()
            .unwrap_or("GitLab")
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect();
        Ok(Connected {
            connection: ConnectionRef::new(Provider::Gitlab, format!("{}:{id}", self.token_host)),
            account,
            tokens: Some(Tokens {
                access: Secret::new(token),
                refresh: None,
                expires_at_ms,
            }),
        })
    }

    /// Whether `c` reads with a personal access token (no hooks, no refresh, no revoking).
    pub(crate) async fn personal(&self, c: &ConnectionRef) -> Result<bool> {
        Ok(personal(&self.vault.read(c).await?.tokens))
    }

    /// Revoke both tokens of `c`. Tokens GitLab no longer knows count as revoked. A personal
    /// access token is left alone: the person who made it revokes it at GitLab.
    pub(crate) async fn revoke(&self, c: &ConnectionRef) -> Result<()> {
        let held = match self.vault.read(c).await {
            Ok(h) => h,
            Err(ConnectorError::Revoked | ConnectorError::NotFound) => return Ok(()),
            Err(e) => return Err(e),
        };
        self.revoke_tokens(&held.tokens).await
    }

    /// Revoke both tokens of a pair at GitLab; nothing for a personal access token.
    pub(crate) async fn revoke_tokens(&self, tokens: &Tokens) -> Result<()> {
        if personal(tokens) {
            return Ok(());
        }
        let s = &self.settings;
        let mut kept = vec![tokens.access.clone()];
        kept.extend(tokens.refresh.clone());
        for token in kept {
            let request = self.client.post(format!("{}/oauth/revoke", s.url)).form(&[
                ("client_id", s.client_id.as_str()),
                ("client_secret", s.client_secret.expose()),
                ("token", token.expose()),
            ]);
            match self.send(request).await {
                Ok(_) | Err(Ok(Unauthorized)) | Err(Err(ConnectorError::NotFound)) => {}
                Err(Err(ConnectorError::Invalid(_))) => {}
                Err(Err(e)) => return Err(e),
            }
        }
        Ok(())
    }
}

#[async_trait]
impl Refresh for GitLab {
    /// The refresh token swapped for new tokens; GitLab rotates it. A refused one is `Revoked`.
    async fn refresh(&self, old: &Tokens) -> Result<Tokens> {
        let Some(refresh) = &old.refresh else {
            return Err(ConnectorError::Revoked);
        };
        self.token(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.expose()),
        ])
        .await
    }
}

/// Whether an answer says the grant is gone (`invalid_grant`).
fn grant_gone(status: StatusCode, body: &[u8]) -> bool {
    matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED)
        && serde_json::from_slice::<ErrorAnswer>(body)
            .ok()
            .and_then(|e| e.error)
            .is_some_and(|e| e == "invalid_grant")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tokens_end_is_the_end_of_its_day_in_utc() {
        assert_eq!(days_from_civil("1970-01-01"), Some(0));
        assert_eq!(days_from_civil("2000-03-01"), Some(11_017));
        assert_eq!(days_from_civil("2027-03-04"), Some(20_881));
        assert_eq!(end_of_day_ms("1970-01-01"), Some(86_400_000));
        for bad in ["", "2027-13-01", "2027-01-32", "x-1-1", "1969-12-31"] {
            assert_eq!(end_of_day_ms(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_challenge_is_the_verifiers_sha256() {
        // Computed apart: printf %s <verifier> | openssl dgst -sha256 -binary | base64url.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWEOEjXk"),
            "TP3DZQl9rJnri9eRuZaFS6Q7czCrth7sEZC00LreApo"
        );
    }
}
