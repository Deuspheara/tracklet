//! Google's push service (Firebase Cloud Messaging, HTTP v1), spoken with an access token the
//! project's service account asks for. Owns: `Fcm`, `FcmConfig`.
use super::jwt::{self, Key};
use super::{Device, Message, Outcome};
use anyhow::Context;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

const HOST: &str = "https://fcm.googleapis.com";
const SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
/// An access token is renewed this long before it ends.
const EARLY: u64 = 5 * 60;

#[derive(Clone, Debug)]
pub struct FcmConfig {
    /// The service account's JSON file, as text.
    pub account: String,
}

/// The parts of a service account file that sending needs.
#[derive(Deserialize)]
struct Account {
    project_id: String,
    client_email: String,
    private_key: String,
    token_uri: String,
}

#[derive(Deserialize)]
struct Granted {
    access_token: String,
    expires_in: u64,
}

pub struct Fcm {
    http: reqwest::Client,
    key: Key,
    project: String,
    email: String,
    token_uri: String,
    /// The access token and until when it serves, in seconds.
    token: Mutex<Option<(String, u64)>>,
    host: String,
}

fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Fcm {
    pub fn new(config: &FcmConfig) -> anyhow::Result<Fcm> {
        let account: Account = serde_json::from_str(&config.account)
            .context("FCM_SERVICE_ACCOUNT is not a service account file")?;
        Ok(Fcm {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .build()?,
            key: Key::rs256(&account.private_key)?,
            project: account.project_id,
            email: account.client_email,
            token_uri: account.token_uri,
            token: Mutex::new(None),
            host: HOST.into(),
        })
    }

    async fn access(&self) -> anyhow::Result<String> {
        let mut kept = self.token.lock().await;
        let now = seconds();
        if let Some((token, until)) = kept.as_ref()
            && now < *until
        {
            return Ok(token.clone());
        }
        let assertion = jwt::signed(
            &self.key,
            &json!({ "alg": "RS256", "typ": "JWT" }),
            &json!({
                "iss": self.email, "scope": SCOPE, "aud": self.token_uri,
                "iat": now, "exp": now + 3600,
            }),
        )?;
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer")
            .append_pair("assertion", &assertion)
            .finish();
        let granted: Granted = self
            .http
            .post(&self.token_uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let until = now + granted.expires_in.saturating_sub(EARLY);
        *kept = Some((granted.access_token.clone(), until));
        Ok(granted.access_token)
    }

    fn body(device: &Device, message: &Message) -> Value {
        json!({ "message": {
            "token": device.token,
            "notification": { "title": message.title, "body": message.body },
            // Handed to the app when the notification is pressed.
            "data": { "url": message.url },
            "android": {
                "priority": "HIGH",
                // Sent again, it replaces itself.
                "notification": { "tag": message.id.simple().to_string() },
            },
        }})
    }

    pub async fn send(&self, device: &Device, message: &Message) -> Outcome {
        let access = match self.access().await {
            Ok(access) => access,
            Err(e) => return Outcome::Retry(format!("no access token: {e}")),
        };
        let sent = self
            .http
            .post(format!(
                "{}/v1/projects/{}/messages:send",
                self.host, self.project
            ))
            .bearer_auth(access)
            .json(&Self::body(device, message))
            .send()
            .await;
        let answer = match sent {
            Ok(answer) => answer,
            Err(e) => return Outcome::Retry(e.without_url().to_string()),
        };
        let status = answer.status().as_u16();
        if status == 200 {
            return Outcome::Delivered;
        }
        let said: Value = answer.json().await.unwrap_or_default();
        let code = said["error"]["details"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|d| d["errorCode"].as_str())
            .unwrap_or_default();
        match (status, code) {
            (404, _) | (_, "UNREGISTERED") => Outcome::Gone,
            _ => {
                if status == 401 {
                    *self.token.lock().await = None;
                }
                Outcome::Retry(format!("Google answered {status} {code}"))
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

    #[tokio::test]
    async fn an_access_token_is_asked_for_once_and_an_unregistered_phone_is_gone() {
        let (key, public) = jwt::testing::rs256();
        let (base, seen) = serve(|request: &Seen| {
            if request.path == "/token" {
                return (
                    200,
                    json!({ "access_token": "granted", "expires_in": 3600 }),
                );
            }
            if request.body.contains("\"dead\"") {
                let details = json!([{ "errorCode": "UNREGISTERED" }]);
                (404, json!({ "error": { "details": details } }))
            } else {
                (200, json!({ "name": "sent" }))
            }
        })
        .await;
        let account = json!({
            "project_id": "tracklet-test",
            "client_email": "push@tracklet-test.iam",
            "private_key": key,
            "token_uri": format!("{base}/token"),
        });
        let mut fcm = Fcm::new(&FcmConfig {
            account: account.to_string(),
        })
        .unwrap();
        fcm.host = base;
        let device = |token: &str| Device {
            platform: Platform::Android,
            token: token.into(),
            sandbox: false,
        };
        let message = Message {
            id: Uuid::from_u128(7),
            title: "ENG-1 Fix it".into(),
            body: "Grace commented".into(),
            url: "https://t.test/open#ENG-1".into(),
            thread: "ENG-1".into(),
            badge: 1,
        };

        assert_eq!(
            fcm.send(&device("alive"), &message).await,
            Outcome::Delivered
        );
        assert_eq!(fcm.send(&device("dead"), &message).await, Outcome::Gone);

        let seen = seen.lock();
        let paths: Vec<&str> = seen.iter().map(|r| r.path.as_str()).collect();
        let sending = "/v1/projects/tracklet-test/messages:send";
        assert_eq!(paths, ["/token", sending, sending]);
        let assertion = url::form_urlencoded::parse(seen[0].body.as_bytes())
            .find(|(k, _)| k == "assertion")
            .unwrap()
            .1
            .into_owned();
        let claims = jwt::testing::verified(&assertion, &public, true);
        assert_eq!(claims["iss"], "push@tracklet-test.iam");
        assert_eq!(seen[1].header("authorization"), "Bearer granted");
        let body: Value = serde_json::from_str(&seen[1].body).unwrap();
        assert_eq!(body["message"]["token"], "alive");
        assert_eq!(body["message"]["data"]["url"], "https://t.test/open#ENG-1");
    }
}
