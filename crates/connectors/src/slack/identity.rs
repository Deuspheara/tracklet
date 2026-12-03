//! Sign in with Slack (OpenID Connect), used only to link a person to their Tracklet account
//! (ADR 0032, section 3). The ID token is taken straight from Slack's token address with the
//! app's secret, over TLS: its claims are read, its audience, nonce and expiry checked. The access
//! token Slack also hands over is dropped at once.
//!
//! Owns: `authorize_url`, `Slack::identify`, `Person`.
//! Not allowed: keeping any token of a person.
use super::{Slack, is_slack_id};
use crate::gitlab::http::now_ms;
use crate::*;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

/// A Slack user, as Slack itself said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub user: String,
    pub team: String,
    pub name: String,
}

/// Where to send the person: Slack's OpenID authorization for the Slack workspace `team`.
pub fn authorize_url(s: &super::Settings, state: &str, nonce: &str, team: &str) -> Result<String> {
    let url = url::Url::parse_with_params(
        &format!("{}/openid/connect/authorize", s.web_url),
        [
            ("response_type", "code"),
            ("scope", "openid profile"),
            ("client_id", s.client_id.as_str()),
            ("redirect_uri", s.identity_callback.as_str()),
            ("state", state),
            ("nonce", nonce),
            ("team", team),
        ],
    )
    .map_err(|e| ConnectorError::Invalid(format!("Slack's address: {e}")))?;
    Ok(url.into())
}

impl Slack {
    /// The code exchanged for who signed in; `nonce` must be the one sent.
    pub async fn identify(&self, code: &str, nonce: &str) -> Result<Person> {
        let refused = || ConnectorError::Refused("Slack did not confirm who you are".into());
        if code.is_empty() || code.len() > 512 || nonce.is_empty() {
            return Err(refused());
        }
        let s = &self.settings;
        let request = self
            .client
            .post(format!("{}/openid.connect.token", s.api_url))
            .form(&[
                ("client_id", s.client_id.as_str()),
                ("client_secret", s.client_secret.expose()),
                ("code", code),
                ("grant_type", "authorization_code"),
                ("redirect_uri", s.identity_callback.as_str()),
            ]);
        let answer = match self.send_plain(request).await {
            Ok(a) => a,
            Err(ConnectorError::Invalid(_) | ConnectorError::Revoked) => return Err(refused()),
            Err(e) => return Err(e),
        };
        let claims = answer["id_token"]
            .as_str()
            .and_then(claims_of)
            .ok_or_else(refused)?;
        person(&claims, &s.client_id, nonce, now_ms() / 1000).ok_or_else(refused)
    }
}

/// The claims of a JSON Web Token, unverified (see the module's header).
fn claims_of(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    if payload.len() > 16 * 1024 {
        return None;
    }
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()
}

/// Who the claims name, when they are for this app, this flow and still valid.
fn person(claims: &Value, client_id: &str, nonce: &str, now: i64) -> Option<Person> {
    let aud_ok = match &claims["aud"] {
        Value::String(a) => a == client_id,
        Value::Array(list) => list.iter().any(|a| a.as_str() == Some(client_id)),
        _ => false,
    };
    let nonce_ok = claims["nonce"].as_str() == Some(nonce);
    let fresh = claims["exp"].as_i64().is_some_and(|exp| exp > now);
    if !(aud_ok && nonce_ok && fresh) {
        return None;
    }
    let id = |k: &str| {
        claims[k]
            .as_str()
            .filter(|v| is_slack_id(v))
            .map(str::to_string)
    };
    let name: String = claims["name"]
        .as_str()
        .unwrap_or("Slack")
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect();
    Some(Person {
        user: id("https://slack.com/user_id")?,
        team: id("https://slack.com/team_id")?,
        name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claims_must_be_for_this_app_and_flow() {
        let claims = json!({
            "aud": "app", "nonce": "n1", "exp": 200,
            "https://slack.com/user_id": "U1", "https://slack.com/team_id": "T1", "name": "Ada",
        });
        let p = person(&claims, "app", "n1", 100).unwrap();
        assert_eq!((p.user.as_str(), p.team.as_str()), ("U1", "T1"));
        assert!(person(&claims, "other", "n1", 100).is_none());
        assert!(person(&claims, "app", "n2", 100).is_none());
        assert!(person(&claims, "app", "n1", 300).is_none());
        let token = format!("x.{}.y", URL_SAFE_NO_PAD.encode(claims.to_string()));
        assert_eq!(claims_of(&token), Some(claims));
    }
}
