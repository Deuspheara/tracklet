//! Who is calling: the app (a token signed with its key, ten minutes), an installation (a token
//! GitHub makes for it, an hour) and, once while connecting, the person.
//!
//! Owns: `AppKey`, `Token`, `app_token`, `installation_token`, `confirm_installation`,
//! `uninstall`.
//! Not allowed: keeping the person's token, or storing any token.
use super::{GitHubApp, MAX_PAGES};
use crate::*;
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use reqwest::Method;
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// An installation token is used for this long of the hour it lives.
const TOKEN_LIFE: Duration = Duration::from_secs(50 * 60);

pub(crate) struct AppKey(RsaKeyPair);

impl AppKey {
    /// The key file GitHub hands out (`BEGIN RSA PRIVATE KEY`), or the same key as PKCS #8.
    pub(crate) fn read(pem: &str) -> anyhow::Result<Self> {
        let body: String = pem
            .lines()
            .map(str::trim)
            .skip_while(|l| !l.starts_with("-----BEGIN"))
            .skip(1)
            .take_while(|l| !l.starts_with("-----END"))
            .collect();
        anyhow::ensure!(!body.is_empty(), "no PEM private key");
        let der = STANDARD.decode(body)?;
        let key = if pem.contains("BEGIN RSA PRIVATE KEY") {
            RsaKeyPair::from_der(&der)
        } else {
            RsaKeyPair::from_pkcs8(&der)
        };
        key.map(Self)
            .map_err(|e| anyhow::anyhow!("not an RSA private key: {e}"))
    }

    fn sign(&self, claims: &Value) -> Result<String> {
        let part = |v: &Value| URL_SAFE_NO_PAD.encode(v.to_string());
        let message = format!(
            "{}.{}",
            part(&json!({ "alg": "RS256", "typ": "JWT" })),
            part(claims)
        );
        let mut signature = vec![0; self.0.public_modulus_len()];
        self.0
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                message.as_bytes(),
                &mut signature,
            )
            .map_err(|_| ConnectorError::Invalid("the app's key could not sign".into()))?;
        Ok(format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }
}

#[derive(Clone)]
pub(crate) struct Token {
    value: String,
    until: Instant,
}

impl GitHubApp {
    /// The app's own token. Dated a minute back, for clocks that differ.
    pub(crate) fn app_token(&self) -> Result<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.key.sign(&json!({
            "iat": now - 60,
            "exp": now + 9 * 60,
            "iss": self.settings.app_id,
        }))
    }

    /// A token for what `c` may reach, made when there is none that still serves.
    pub(crate) async fn installation_token(&self, c: &ConnectionRef) -> Result<String> {
        let kept = self.tokens.lock().get(&c.external_id).cloned();
        if let Some(token) = kept.filter(|t| t.until > Instant::now()) {
            return Ok(token.value);
        }
        let id = installation(c)?;
        let request = self
            .request(
                Method::POST,
                &format!("/app/installations/{id}/access_tokens"),
            )
            .bearer_auth(self.app_token()?);
        // Gone (404), suspended (403) or refused (401): the installation is of no use any more.
        let answer = match self.send(request).await {
            Err(ConnectorError::NotFound | ConnectorError::Refused(_)) => {
                return Err(ConnectorError::Revoked);
            }
            other => other?,
        };
        let value = answer.json()?["token"]
            .as_str()
            .ok_or_else(|| ConnectorError::Invalid("GitHub sent no token".into()))?
            .to_string();
        let token = Token {
            value: value.clone(),
            until: Instant::now() + TOKEN_LIFE,
        };
        self.tokens.lock().insert(c.external_id.clone(), token);
        Ok(value)
    }

    pub(crate) fn forget_token(&self, c: &ConnectionRef) {
        self.tokens.lock().remove(&c.external_id);
    }

    /// The person's token for the code GitHub sent back with them. Used once, here.
    async fn person_token(&self, code: &str) -> Result<String> {
        let refused = || ConnectorError::Refused("GitHub did not accept the sign-in code".into());
        if code.is_empty() {
            return Err(refused());
        }
        let url = format!("{}/login/oauth/access_token", self.settings.web_url);
        let request = self
            .client
            .post(url)
            .header("accept", "application/json")
            .form(&[
                ("client_id", self.settings.client_id.as_str()),
                ("client_secret", self.settings.client_secret.as_str()),
                ("code", code),
            ]);
        let answer = self.send(request).await?;
        answer.json()?["access_token"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(refused)
    }

    /// The installation the browser names, only if the person who agreed can reach it.
    pub(crate) async fn confirm_installation(&self, back: &ConnectReturn) -> Result<Connected> {
        let claimed: u64 = back
            .claimed_id
            .parse()
            .map_err(|_| ConnectorError::Refused("not an installation".into()))?;
        let person = self.person_token(&back.code).await?;
        let mut theirs = false;
        for page in 1..=MAX_PAGES {
            let request = self
                .request(Method::GET, "/user/installations")
                .query(&[("per_page", "100"), ("page", &page.to_string())])
                .bearer_auth(&person);
            let answer = self.send(request).await?;
            let listed = answer.json()?["installations"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            theirs = listed.iter().any(|i| i["id"].as_u64() == Some(claimed));
            if theirs || listed.len() < 100 {
                break;
            }
        }
        if !theirs {
            return Err(ConnectorError::Refused(
                "that installation is not one you can manage".into(),
            ));
        }
        let request = self
            .request(Method::GET, &format!("/app/installations/{claimed}"))
            .bearer_auth(self.app_token()?);
        let found = self.send(request).await?;
        let found = found.json()?;
        if !found["suspended_at"].is_null() {
            return Err(ConnectorError::Refused(
                "the installation is suspended on GitHub".into(),
            ));
        }
        Ok(Connected {
            connection: ConnectionRef {
                provider: Provider::Github,
                external_id: claimed.to_string(),
            },
            account: found["account"]["login"]
                .as_str()
                .unwrap_or("GitHub")
                .chars()
                .take(100)
                .collect(),
        })
    }

    /// Remove the app from the account. Already gone is done.
    pub(crate) async fn uninstall(&self, c: &ConnectionRef) -> Result<()> {
        let id = installation(c)?;
        self.forget_token(c);
        let request = self
            .request(Method::DELETE, &format!("/app/installations/{id}"))
            .bearer_auth(self.app_token()?);
        match self.send(request).await {
            Ok(_) | Err(ConnectorError::NotFound) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// The installation number of `c`: what goes into a path is checked.
fn installation(c: &ConnectionRef) -> Result<u64> {
    c.external_id
        .parse()
        .map_err(|_| ConnectorError::Invalid("not an installation".into()))
}
