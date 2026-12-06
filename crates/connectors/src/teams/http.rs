//! Calls out of the bot: its own token (client credentials in the operator's tenant, scope
//! `https://api.botframework.com/.default`, kept in memory until five minutes before it ends),
//! and the Bot Connector at a checked `serviceUrl`: a team's channels, a message to a channel.
//!
//! Owns: `Teams::channels`, `Teams::post`, `get_json`, the bot's token.
//! Not allowed: sending the token anywhere but a `serviceUrl` that `Teams::service_url` took,
//! copying an answer's words into an error, following a redirect.
use super::{Channel, Teams, is_conversation_id};
use crate::gitlab::http::{MARGIN_MS, encode, now_ms};
use crate::*;
use reqwest::{Method, RequestBuilder, StatusCode, header};
use serde_json::Value;
use std::time::Duration;

/// Longest answer read.
const MAX_BODY: usize = 1 << 20;
const DEFAULT_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);
/// What the bot's token is for.
const SCOPE: &str = "https://api.botframework.com/.default";
/// Most channels taken from one team.
const MAX_CHANNELS: usize = 500;

/// One answer: its status and its body, bounded.
struct Said {
    status: StatusCode,
    wait: Duration,
    body: Vec<u8>,
}

impl Said {
    fn json(&self) -> Result<Value> {
        serde_json::from_slice(&self.body)
            .map_err(|_| ConnectorError::Invalid("Microsoft did not answer in JSON".into()))
    }
}

fn wait(headers: &header::HeaderMap) -> Duration {
    headers
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(DEFAULT_WAIT, |s| Duration::from_secs(s).min(LONGEST_WAIT))
}

impl Teams {
    async fn send(&self, request: RequestBuilder) -> Result<Said> {
        let unavailable = |e: reqwest::Error| {
            ConnectorError::Unavailable(format!("Microsoft: {}", e.without_url()))
        };
        let mut response = request.send().await.map_err(unavailable)?;
        let status = response.status();
        let wait = wait(response.headers());
        let mut body = vec![];
        while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
            if body.len() + chunk.len() > MAX_BODY {
                return Err(ConnectorError::Invalid(
                    "Microsoft's answer is too large".into(),
                ));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Said { status, wait, body })
    }

    /// A public document (the Bot Connector's metadata and keys).
    pub(crate) async fn get_json(&self, url: &str) -> Result<Value> {
        let said = self.send(self.client.get(url)).await?;
        if !said.status.is_success() {
            return Err(ConnectorError::Unavailable(format!(
                "Microsoft answered {}",
                said.status.as_u16()
            )));
        }
        said.json()
    }

    /// The bot's token, asked again when it ends within five minutes or `fresh`.
    async fn bot_token(&self, fresh: bool) -> Result<Secret> {
        if !fresh
            && let Some((token, until)) = self.token.lock().clone()
            && until - MARGIN_MS > now_ms()
        {
            return Ok(token);
        }
        let s = &self.settings;
        let request = self
            .client
            .post(format!("{}/{}/oauth2/v2.0/token", s.login_url, s.tenant_id))
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", s.app_id.as_str()),
                ("client_secret", s.app_secret.expose()),
                ("scope", SCOPE),
            ]);
        let said = self.send(request).await?;
        match said.status {
            s if s.is_success() => {}
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED => {
                // A wrong or expired secret: the operator must act; nothing per connection.
                return Err(ConnectorError::Refused(
                    "Microsoft refused the bot's credentials (TEAMS_APP_SECRET)".into(),
                ));
            }
            StatusCode::TOO_MANY_REQUESTS => return Err(ConnectorError::RateLimited(said.wait)),
            s => {
                return Err(ConnectorError::Unavailable(format!(
                    "Microsoft's sign-in answered {}",
                    s.as_u16()
                )));
            }
        }
        let answer = said.json()?;
        let token = answer["access_token"]
            .as_str()
            .filter(|t| !t.is_empty() && t.len() <= 16 * 1024)
            .ok_or_else(|| ConnectorError::Invalid("Microsoft sent no token".into()))?;
        let life = answer["expires_in"]
            .as_i64()
            .unwrap_or(3600)
            .clamp(60, 86_400);
        let token = Secret::new(token.to_string());
        *self.token.lock() = Some((token.clone(), now_ms() + life * 1000));
        Ok(token)
    }

    /// One call to the Bot Connector at `service_url` (as `service_url()` gave it), with the
    /// bot's token; asked once more with a new token when the first is refused.
    async fn connector(
        &self,
        method: Method,
        service_url: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value> {
        let base = self
            .service_url(service_url)
            .ok_or_else(|| ConnectorError::Invalid("not a Bot Connector address".into()))?;
        let url = format!("{base}{path}");
        for fresh in [false, true] {
            let token = self.bot_token(fresh).await?;
            let mut request = self
                .client
                .request(method.clone(), &url)
                .bearer_auth(token.expose())
                .header(header::ACCEPT, "application/json");
            if let Some(b) = body {
                request = request.json(b);
            }
            let said = self.send(request).await?;
            match said.status {
                s if s.is_success() => {
                    return if said.body.is_empty() {
                        Ok(Value::Null)
                    } else {
                        said.json()
                    };
                }
                StatusCode::UNAUTHORIZED if !fresh => continue,
                StatusCode::UNAUTHORIZED => return Err(ConnectorError::Revoked),
                // The bot is not in that team or conversation (any more).
                StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
                    return Err(ConnectorError::NotFound);
                }
                StatusCode::TOO_MANY_REQUESTS => {
                    return Err(ConnectorError::RateLimited(said.wait));
                }
                s if s.is_server_error() => {
                    return Err(ConnectorError::Unavailable(format!(
                        "Teams answered {}",
                        s.as_u16()
                    )));
                }
                s => {
                    return Err(ConnectorError::Invalid(format!(
                        "Teams answered {}",
                        s.as_u16()
                    )));
                }
            }
        }
        Err(ConnectorError::Revoked)
    }

    /// The standard channels of team `team` (its General channel has no name), as the Bot
    /// Connector lists them to a bot in the team.
    pub async fn channels(&self, service_url: &str, team: &str) -> Result<Vec<Channel>> {
        if !is_conversation_id(team) {
            return Err(ConnectorError::Invalid("not a team id".into()));
        }
        let path = format!("v3/teams/{}/conversations", encode(team));
        let answer = self
            .connector(Method::GET, service_url, &path, None)
            .await?;
        Ok(answer["conversations"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_CHANNELS)
            .filter_map(channel_of)
            .collect())
    }

    /// Post `activity` (a message) as a new post in channel `channel`.
    pub async fn post(&self, service_url: &str, channel: &str, activity: &Value) -> Result<()> {
        if !is_conversation_id(channel) {
            return Err(ConnectorError::Invalid("not a channel id".into()));
        }
        let path = format!("v3/conversations/{}/activities", encode(channel));
        self.connector(Method::POST, service_url, &path, Some(activity))
            .await
            .map(|_| ())
    }
}

/// A channel from the Bot Connector, when the bot may post to everyone in the team there: not a
/// private or shared channel, when Teams says which it is.
pub fn channel_of(v: &Value) -> Option<Channel> {
    let kind = v["membershipType"].as_str().unwrap_or("standard");
    if !kind.eq_ignore_ascii_case("standard") {
        return None;
    }
    let id = v["id"].as_str().filter(|id| is_conversation_id(id))?;
    let name = v["name"]
        .as_str()
        .map(|n| {
            n.chars()
                .filter(|c| !c.is_control())
                .take(80)
                .collect::<String>()
        })
        .filter(|n| !n.trim().is_empty());
    Some(Channel {
        id: id.to_string(),
        name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_standard_channels_are_taken() {
        let general = json!({"id": "19:g@thread.tacv2"});
        assert_eq!(
            channel_of(&general),
            Some(Channel {
                id: "19:g@thread.tacv2".into(),
                name: None
            })
        );
        let eng =
            json!({"id": "19:e@thread.tacv2", "name": "eng\u{7}", "membershipType": "standard"});
        assert_eq!(channel_of(&eng).unwrap().name.as_deref(), Some("eng"));
        for kind in ["private", "shared"] {
            let ch = json!({"id": "19:p@thread.tacv2", "name": "x", "membershipType": kind});
            assert!(channel_of(&ch).is_none(), "{kind}");
        }
        assert!(channel_of(&json!({"id": "../x"})).is_none());
    }
}
