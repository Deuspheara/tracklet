//! One call to Slack's Web API and what its answer means, with the connection's bot token from
//! the vault: refreshed shortly before it ends (when Slack rotates tokens), and once more when
//! Slack refuses it early. Also the install itself, the refresh, and the uninstall.
//!
//! Owns: `Slack::call`, `install`, `uninstall`, the `Refresh` of `Slack`, `error_code`.
//! Not allowed: copying an answer's words into an error (only a checked error code), following a
//! redirect.
use super::{Slack, is_slack_id};
use crate::gitlab::http::{MARGIN_MS, now_ms};
use crate::*;
use async_trait::async_trait;
use reqwest::{RequestBuilder, StatusCode, header};
use serde_json::Value;
use std::time::Duration;

/// Longest answer read.
const MAX_BODY: usize = 4 << 20;
const DEFAULT_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);
/// Codes that say the token is refused: worth one refresh, then the connection is over.
const REFUSED: [&str; 5] = [
    "invalid_auth",
    "not_authed",
    "token_revoked",
    "token_expired",
    "account_inactive",
];
/// Codes about one thing (a channel, a message), not the connection.
const MISSING: [&str; 8] = [
    "channel_not_found",
    "not_in_channel",
    "is_archived",
    "user_not_found",
    "message_not_found",
    "cannot_unfurl_url",
    "expired_trigger_id",
    "cannot_dm_bot",
];

/// Slack's error code, when it is one: a short lower-case word. Anything else is not repeated.
pub fn error_code(answer: &Value) -> &str {
    answer["error"]
        .as_str()
        .filter(|e| {
            !e.is_empty() && e.len() <= 40 && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        })
        .unwrap_or("unknown_error")
}

/// What one answer was.
enum Said {
    Ok(Value),
    Refused,
    Failed(ConnectorError),
}

impl Slack {
    fn method_url(&self, method: &str) -> String {
        format!("{}/{method}", self.settings.api_url)
    }

    async fn send(&self, request: RequestBuilder) -> Said {
        let response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                return Said::Failed(ConnectorError::Unavailable(format!(
                    "Slack: {}",
                    e.without_url()
                )));
            }
        };
        let status = response.status();
        let wait = response
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok())
            .map_or(DEFAULT_WAIT, |s| Duration::from_secs(s).min(LONGEST_WAIT));
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Said::Failed(ConnectorError::RateLimited(wait));
        }
        if status.is_server_error() {
            return Said::Failed(ConnectorError::Unavailable(format!(
                "Slack answered {status}"
            )));
        }
        let mut response = response;
        let mut body = vec![];
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) if body.len() + chunk.len() > MAX_BODY => {
                    return Said::Failed(ConnectorError::Invalid(
                        "Slack's answer is too large".into(),
                    ));
                }
                Ok(Some(chunk)) => body.extend_from_slice(&chunk),
                Ok(None) => break,
                Err(e) => {
                    return Said::Failed(ConnectorError::Unavailable(format!(
                        "Slack: {}",
                        e.without_url()
                    )));
                }
            }
        }
        if !status.is_success() {
            return Said::Failed(ConnectorError::Invalid(format!("Slack answered {status}")));
        }
        let Ok(answer) = serde_json::from_slice::<Value>(&body) else {
            return Said::Failed(ConnectorError::Invalid(
                "Slack did not answer in JSON".into(),
            ));
        };
        if answer["ok"].as_bool() == Some(true) {
            return Said::Ok(answer);
        }
        let code = error_code(&answer);
        if REFUSED.contains(&code) {
            return Said::Refused;
        }
        Said::Failed(match code {
            "ratelimited" => ConnectorError::RateLimited(wait),
            c if MISSING.contains(&c) => ConnectorError::NotFound,
            "internal_error" | "fatal_error" | "service_unavailable" | "request_timeout" => {
                ConnectorError::Unavailable(format!("Slack: {code}"))
            }
            c => ConnectorError::Invalid(format!("Slack: {c}")),
        })
    }

    /// Call `method` as the bot of `c` with a JSON body.
    pub async fn call(&self, c: &ConnectionRef, method: &str, body: Value) -> Result<Value> {
        let mut held = self.vault.read(c).await?;
        if held.tokens.ending(now_ms(), MARGIN_MS) {
            held = self.vault.refresh(c, held.generation, self).await?;
        }
        let build = |token: &Secret| {
            self.client
                .post(self.method_url(method))
                .bearer_auth(token.expose())
                .form(&form_of(&body))
        };
        match self.send(build(&held.tokens.access)).await {
            Said::Ok(answer) => return Ok(answer),
            Said::Failed(e) => return Err(e),
            Said::Refused => {}
        }
        // Without a refresh token there is nothing to try: the installation is gone.
        if held.tokens.refresh.is_none() {
            return Err(ConnectorError::Revoked);
        }
        let held = self.vault.refresh(c, held.generation, self).await?;
        match self.send(build(&held.tokens.access)).await {
            Said::Ok(answer) => Ok(answer),
            Said::Failed(e) => Err(e),
            Said::Refused => Err(ConnectorError::Revoked),
        }
    }

    /// A call that carries its own credentials.
    pub(crate) async fn send_plain(&self, request: RequestBuilder) -> Result<Value> {
        match self.send(request).await {
            Said::Ok(answer) => Ok(answer),
            Said::Refused => Err(ConnectorError::Revoked),
            Said::Failed(e) => Err(e),
        }
    }

    /// `oauth.v2.access` with `form` and the app's own credentials.
    async fn token(&self, form: &[(&str, &str)]) -> Result<Value> {
        let s = &self.settings;
        let mut all: Vec<(&str, &str)> = vec![
            ("client_id", s.client_id.as_str()),
            ("client_secret", s.client_secret.expose()),
        ];
        all.extend_from_slice(form);
        let request = self
            .client
            .post(self.method_url("oauth.v2.access"))
            .form(&all);
        match self.send(request).await {
            Said::Ok(answer) => Ok(answer),
            Said::Refused => Err(ConnectorError::Revoked),
            // Only Slack's words for a grant that is gone end it; anything else may pass.
            Said::Failed(ConnectorError::Invalid(why)) if grant_gone(&why) => {
                Err(ConnectorError::Revoked)
            }
            Said::Failed(e) => Err(e),
        }
    }

    /// The install's code exchanged: a bot token for one Slack workspace.
    pub(crate) async fn install(&self, back: &ConnectReturn) -> Result<Connected> {
        let refused = || ConnectorError::Refused("Slack did not accept the install".into());
        if back.code.is_empty() || back.code.len() > 512 {
            return Err(refused());
        }
        let answer = match self
            .token(&[
                ("code", back.code.as_str()),
                ("redirect_uri", self.settings.callback.as_str()),
            ])
            .await
        {
            Ok(a) => a,
            Err(ConnectorError::Revoked) => return Err(refused()),
            Err(e) => return Err(e),
        };
        if answer["is_enterprise_install"].as_bool() == Some(true) {
            // Never kept; the installation itself is the organisation's to remove.
            return Err(ConnectorError::Refused(
                "Tracklet installs in one Slack workspace, not a whole organisation".into(),
            ));
        }
        if answer["token_type"].as_str() != Some("bot")
            || answer["app_id"].as_str() != Some(self.settings.app_id.as_str())
        {
            return Err(refused());
        }
        let team = answer["team"]["id"]
            .as_str()
            .filter(|t| is_slack_id(t))
            .ok_or_else(refused)?;
        let name: String = answer["team"]["name"]
            .as_str()
            .unwrap_or("Slack")
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect();
        let tokens = tokens(&answer).ok_or_else(refused)?;
        Ok(Connected {
            connection: ConnectionRef::new(Provider::Slack, team),
            account: name,
            tokens: Some(tokens),
        })
    }

    /// The app removed from the Slack workspace of `c`.
    pub(crate) async fn uninstall(&self, c: &ConnectionRef) -> Result<()> {
        let s = &self.settings;
        let held = match self.vault.read(c).await {
            Ok(h) => h,
            Err(ConnectorError::Revoked | ConnectorError::NotFound) => return Ok(()),
            Err(e) => return Err(e),
        };
        let request = self
            .client
            .post(self.method_url("apps.uninstall"))
            .bearer_auth(held.tokens.access.expose())
            .form(&[
                ("client_id", s.client_id.as_str()),
                ("client_secret", s.client_secret.expose()),
            ]);
        match self.send(request).await {
            Said::Ok(_) | Said::Refused => Ok(()),
            Said::Failed(e) => Err(e),
        }
    }
}

/// Whether an error says the code or refresh token is no longer good.
fn grant_gone(why: &str) -> bool {
    [
        "invalid_refresh_token",
        "invalid_code",
        "invalid_grant",
        "code_already_used",
    ]
    .iter()
    .any(|code| why == format!("Slack: {code}"))
}

/// A call's arguments as a form, which every Web API method takes (some read methods take
/// nothing else): text as it is, anything else (blocks, views, flags) as JSON.
fn form_of(body: &Value) -> Vec<(String, String)> {
    body.as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            let text = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            (k.clone(), text)
        })
        .collect()
}

/// The bot token of an answer of `oauth.v2.access`, with its refresh token when Slack rotates.
fn tokens(answer: &Value) -> Option<Tokens> {
    let access = answer["access_token"]
        .as_str()
        .filter(|t| t.starts_with("xoxb-") || t.starts_with("xoxe.xoxb-"))?;
    let refresh = answer["refresh_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .map(Secret::new);
    let life = answer["expires_in"]
        .as_i64()
        .map(|s| s.clamp(60, 30 * 86_400));
    Some(Tokens {
        access: Secret::new(access),
        refresh,
        expires_at_ms: life.map(|s| now_ms() + s * 1000),
    })
}

#[async_trait]
impl Refresh for Slack {
    /// The refresh token swapped at `oauth.v2.access`; Slack rotates it.
    async fn refresh(&self, old: &Tokens) -> Result<Tokens> {
        let Some(refresh) = &old.refresh else {
            return Err(ConnectorError::Revoked);
        };
        let answer = self
            .token(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh.expose()),
            ])
            .await?;
        tokens(&answer).ok_or(ConnectorError::Revoked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn arguments_go_as_a_form() {
        let form = form_of(&json!({"channel": "C1", "limit": 200, "blocks": [{"type": "x"}]}));
        assert!(form.contains(&("channel".into(), "C1".into())));
        assert!(form.contains(&("limit".into(), "200".into())));
        assert!(form.contains(&("blocks".into(), r#"[{"type":"x"}]"#.into())));
        assert!(grant_gone("Slack: invalid_refresh_token") && !grant_gone("Slack: fatal_error"));
    }

    #[test]
    fn only_codes_are_repeated() {
        assert_eq!(
            error_code(&json!({"error": "channel_not_found"})),
            "channel_not_found"
        );
        assert_eq!(
            error_code(&json!({"error": "Bad <stuff>"})),
            "unknown_error"
        );
        assert_eq!(error_code(&json!({})), "unknown_error");
    }

    #[test]
    fn a_bot_token_is_read_with_its_rotation() {
        let t = tokens(&json!({
            "access_token": "xoxe.xoxb-1-abc", "refresh_token": "xoxe-1-r", "expires_in": 43200
        }))
        .unwrap();
        assert!(t.refresh.is_some() && t.expires_at_ms.is_some());
        assert!(tokens(&json!({"access_token": "xoxp-user"})).is_none());
        let plain = tokens(&json!({"access_token": "xoxb-1"})).unwrap();
        assert!(plain.refresh.is_none() && plain.expires_at_ms.is_none());
    }
}
