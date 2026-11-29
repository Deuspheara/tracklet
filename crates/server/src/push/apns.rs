//! Apple's push service (APNs), spoken over HTTP/2 with a token signed by the team's key.
//! Owns: `Apns`, `ApnsConfig`.
use super::jwt::{self, Key};
use super::{Device, Message, Outcome};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HOST: &str = "https://api.push.apple.com";
/// Where the pushes of development builds go.
const SANDBOX: &str = "https://api.sandbox.push.apple.com";
/// Apple refuses a signing token older than an hour, and one renewed within twenty minutes.
const RENEWED: u64 = 40 * 60;
/// How long Apple keeps a push for a phone that is off.
const KEPT: u64 = 24 * 60 * 60;

#[derive(Clone, Debug)]
pub struct ApnsConfig {
    /// The `.p8` file's text.
    pub key: String,
    pub key_id: String,
    pub team_id: String,
    /// The app's bundle id.
    pub topic: String,
}

pub struct Apns {
    http: reqwest::Client,
    key: Key,
    key_id: String,
    team_id: String,
    topic: String,
    /// The signing token and when it was made, in seconds.
    token: Mutex<Option<(String, u64)>>,
    /// Both services at one address, in tests.
    base: Option<String>,
}

fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Apns {
    pub fn new(config: &ApnsConfig) -> anyhow::Result<Apns> {
        Ok(Apns {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .build()?,
            key: Key::es256(&config.key)?,
            key_id: config.key_id.clone(),
            team_id: config.team_id.clone(),
            topic: config.topic.clone(),
            token: Mutex::new(None),
            base: None,
        })
    }

    fn bearer(&self) -> anyhow::Result<String> {
        let now = seconds();
        let mut kept = self.token.lock();
        if let Some((token, made)) = kept.as_ref()
            && now.saturating_sub(*made) < RENEWED
        {
            return Ok(token.clone());
        }
        let token = jwt::signed(
            &self.key,
            &json!({ "alg": "ES256", "kid": self.key_id }),
            &json!({ "iss": self.team_id, "iat": now }),
        )?;
        *kept = Some((token.clone(), now));
        Ok(token)
    }

    fn body(message: &Message) -> Value {
        json!({
            "aps": {
                "alert": { "title": message.title, "body": message.body },
                "badge": message.badge,
                "sound": "default",
                "thread-id": message.thread,
            },
            "url": message.url,
        })
    }

    pub async fn send(&self, device: &Device, message: &Message) -> Outcome {
        let host = match &self.base {
            Some(base) => base.as_str(),
            None if device.sandbox => SANDBOX,
            None => HOST,
        };
        let bearer = match self.bearer() {
            Ok(bearer) => bearer,
            Err(e) => return Outcome::Retry(e.to_string()),
        };
        let sent = self
            .http
            .post(format!("{host}/3/device/{}", device.token))
            .bearer_auth(bearer)
            .header("apns-topic", &self.topic)
            .header("apns-push-type", "alert")
            .header("apns-priority", "10")
            .header("apns-collapse-id", message.id.simple().to_string())
            .header("apns-expiration", (seconds() + KEPT).to_string())
            .json(&Self::body(message))
            .send()
            .await;
        let answer = match sent {
            Ok(answer) => answer,
            // The error would name the address, and so the token.
            Err(e) => return Outcome::Retry(e.without_url().to_string()),
        };
        let status = answer.status().as_u16();
        if status == 200 {
            return Outcome::Delivered;
        }
        let said: Value = answer.json().await.unwrap_or_default();
        let reason = said["reason"].as_str().unwrap_or_default();
        match (status, reason) {
            (410, _) | (400, "BadDeviceToken" | "DeviceTokenNotForTopic") => Outcome::Gone,
            _ => {
                if reason == "ExpiredProviderToken" {
                    *self.token.lock() = None;
                }
                Outcome::Retry(format!("Apple answered {status} {reason}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Platform;
    use super::super::fake::{Seen, serve};
    use super::*;
    use uuid::Uuid;

    fn message() -> Message {
        Message {
            id: Uuid::from_u128(7),
            title: "ENG-1 Fix it".into(),
            body: "Grace mentioned you".into(),
            url: "https://t.test/open#ENG-1".into(),
            thread: "ENG-1".into(),
            badge: 3,
        }
    }

    fn device(token: &str) -> Device {
        Device {
            platform: Platform::Ios,
            token: token.into(),
            sandbox: false,
        }
    }

    #[tokio::test]
    async fn a_push_is_signed_for_the_team_and_a_dead_token_is_said_to_be_gone() {
        let (key, public) = jwt::testing::es256();
        let (base, seen) = serve(|request: &Seen| match request.path.as_str() {
            "/3/device/alive" => (200, json!({})),
            "/3/device/dead" => (410, json!({ "reason": "Unregistered" })),
            _ => (503, json!({ "reason": "ServiceUnavailable" })),
        })
        .await;
        let mut apns = Apns::new(&ApnsConfig {
            key,
            key_id: "KEY".into(),
            team_id: "TEAM".into(),
            topic: "app.test".into(),
        })
        .unwrap();
        apns.base = Some(base);

        assert_eq!(
            apns.send(&device("alive"), &message()).await,
            Outcome::Delivered
        );
        assert_eq!(apns.send(&device("dead"), &message()).await, Outcome::Gone);
        assert!(matches!(
            apns.send(&device("busy"), &message()).await,
            Outcome::Retry(reason) if reason.contains("503") && !reason.contains("busy")
        ));

        let seen = seen.lock();
        let first = &seen[0];
        assert_eq!(first.header("apns-topic"), "app.test");
        assert_eq!(first.header("apns-push-type"), "alert");
        let bearer = first.header("authorization");
        let claims =
            jwt::testing::verified(bearer.strip_prefix("Bearer ").unwrap(), &public, false);
        assert_eq!(claims["iss"], "TEAM");
        // One signing token serves them all.
        assert_eq!(seen[1].header("authorization"), bearer);
        let body: Value = serde_json::from_str(&first.body).unwrap();
        assert_eq!(body["aps"]["alert"]["title"], "ENG-1 Fix it");
        assert_eq!(body["aps"]["badge"], 3);
        assert_eq!(body["url"], "https://t.test/open#ENG-1");
    }
}
