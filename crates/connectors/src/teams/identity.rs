//! Sign in with Microsoft (OpenID Connect, work and school accounts only), used to connect a
//! Microsoft 365 organisation: the tenant of whoever signed in is the connection. PKCE carries
//! the flow's verifier, and the ID token must carry a nonce derived from it. The ID token is
//! taken straight from Microsoft's token address with the app's secret, over TLS (OpenID Connect
//! Core 3.1.3.7): its claims are read and its issuer, audience, nonce and expiry checked. No token
//! is kept; the access token Microsoft also hands over is dropped at once.
//!
//! Owns: `authorize_url`, `Teams::identify`, `Person`, `nonce_of`, `challenge_of`.
//! Not allowed: keeping any token, taking a personal Microsoft account's tenant.
use super::{CONSUMER_TENANT, Settings, Teams, is_tenant_id};
use crate::gitlab::http::now_ms;
use crate::*;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Who signed in, as Microsoft said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// Their organisation's tenant id.
    pub tenant: String,
    /// Their object id in it.
    pub user: String,
    pub name: String,
    /// The domain of their sign-in name (`contoso.com`), when it has one.
    pub domain: Option<String>,
}

impl Person {
    /// The organisation's name to show: the sign-in's domain, else its tenant id.
    pub fn organisation(&self) -> String {
        self.domain
            .clone()
            .unwrap_or_else(|| format!("Microsoft 365 ({})", self.tenant))
    }
}

/// PKCE's challenge for `verifier` (S256).
pub fn challenge_of(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The nonce sent with `verifier`: not the challenge itself, so neither tells of the other.
pub fn nonce_of(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(format!("nonce:{verifier}").as_bytes()))
}

/// Where to send the person: Microsoft's sign-in, for any organisation (`organizations`).
pub fn authorize_url(s: &Settings, state: &str, verifier: &str) -> Result<String> {
    if verifier.len() < 43 {
        return Err(ConnectorError::Invalid("the flow has no verifier".into()));
    }
    let url = url::Url::parse_with_params(
        &format!("{}/organizations/oauth2/v2.0/authorize", s.login_url),
        [
            ("client_id", s.app_id.as_str()),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("redirect_uri", s.callback.as_str()),
            ("scope", "openid profile"),
            ("state", state),
            ("nonce", nonce_of(verifier).as_str()),
            ("code_challenge", challenge_of(verifier).as_str()),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ],
    )
    .map_err(|e| ConnectorError::Invalid(format!("Microsoft's address: {e}")))?;
    Ok(url.into())
}

impl Teams {
    /// The code exchanged for who signed in; `verifier` is the flow's.
    pub async fn identify(&self, code: &str, verifier: &str) -> Result<Person> {
        let refused = || ConnectorError::Refused("Microsoft did not confirm who you are".into());
        if code.is_empty() || code.len() > 4096 || verifier.len() < 43 {
            return Err(refused());
        }
        let s = &self.settings;
        let request = self
            .client
            .post(format!("{}/organizations/oauth2/v2.0/token", s.login_url))
            .form(&[
                ("client_id", s.app_id.as_str()),
                ("client_secret", s.app_secret.expose()),
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", s.callback.as_str()),
                ("code_verifier", verifier),
                ("scope", "openid profile"),
            ]);
        let answer = match self.client_call(request).await? {
            Some(a) => a,
            None => return Err(refused()),
        };
        let claims = answer["id_token"]
            .as_str()
            .and_then(claims_of)
            .ok_or_else(refused)?;
        person(
            &claims,
            &s.login_url,
            &s.app_id,
            &nonce_of(verifier),
            now_ms() / 1000,
        )
        .ok_or_else(refused)
    }

    /// A call that carries the app's own credentials: its JSON, or `None` when Microsoft refused
    /// the code (a 4xx).
    async fn client_call(&self, request: reqwest::RequestBuilder) -> Result<Option<Value>> {
        let response = request
            .send()
            .await
            .map_err(|e| ConnectorError::Unavailable(format!("Microsoft: {}", e.without_url())))?;
        let status = response.status();
        if status.is_client_error() {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(ConnectorError::Unavailable(format!(
                "Microsoft's sign-in answered {}",
                status.as_u16()
            )));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| ConnectorError::Unavailable(format!("Microsoft: {}", e.without_url())))?;
        if bytes.len() > 1 << 20 {
            return Err(ConnectorError::Invalid(
                "Microsoft's answer is too large".into(),
            ));
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| ConnectorError::Invalid("Microsoft did not answer in JSON".into()))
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

/// Who the claims name, when they are this app's, this flow's, still valid, and of an
/// organisation.
fn person(claims: &Value, login_url: &str, app_id: &str, nonce: &str, now: i64) -> Option<Person> {
    let tenant = claims["tid"]
        .as_str()
        .map(str::to_ascii_lowercase)
        .filter(|t| is_tenant_id(t) && t != CONSUMER_TENANT)?;
    // The issuer names the tenant: a token of one organisation cannot pass for another's.
    let issuer = format!("{login_url}/{tenant}/v2.0");
    let iss_ok = claims["iss"]
        .as_str()
        .is_some_and(|i| i.eq_ignore_ascii_case(&issuer));
    let aud_ok = claims["aud"]
        .as_str()
        .is_some_and(|a| a.eq_ignore_ascii_case(app_id));
    let nonce_ok = claims["nonce"].as_str() == Some(nonce);
    let fresh = claims["exp"].as_i64().is_some_and(|exp| exp > now);
    if !(iss_ok && aud_ok && nonce_ok && fresh) {
        return None;
    }
    let user = claims["oid"]
        .as_str()
        .map(str::to_ascii_lowercase)
        .filter(|o| is_tenant_id(o))?;
    let clean = |s: &str, most: usize| -> String {
        s.chars().filter(|c| !c.is_control()).take(most).collect()
    };
    let name = clean(claims["name"].as_str().unwrap_or("Microsoft"), 100);
    let domain = claims["preferred_username"]
        .as_str()
        .and_then(|u| u.rsplit_once('@'))
        .map(|(_, d)| d.to_ascii_lowercase())
        .filter(|d| {
            (3..=100).contains(&d.len())
                && d.contains('.')
                && d.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        });
    Some(Person {
        tenant,
        user,
        name,
        domain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LOGIN: &str = "https://login.microsoftonline.com";
    const APP: &str = "00000000-0000-0000-0000-0000000000aa";
    const TID: &str = "72f988bf-86f1-41af-91ab-2d7cd011db47";

    #[test]
    fn claims_must_be_this_apps_this_flows_and_an_organisations() {
        let claims = json!({
            "iss": format!("{LOGIN}/{TID}/v2.0"), "aud": APP, "nonce": "n1", "exp": 200,
            "tid": TID, "oid": "11111111-2222-3333-4444-555555555555",
            "name": "Ada", "preferred_username": "ada@Contoso.com",
        });
        let p = person(&claims, LOGIN, APP, "n1", 100).unwrap();
        assert_eq!(p.tenant, TID);
        assert_eq!(p.organisation(), "contoso.com");
        assert!(person(&claims, LOGIN, "other", "n1", 100).is_none());
        assert!(person(&claims, LOGIN, APP, "n2", 100).is_none());
        assert!(person(&claims, LOGIN, APP, "n1", 300).is_none());
        let mut other_issuer = claims.clone();
        other_issuer["iss"] = json!(format!("{LOGIN}/{CONSUMER_TENANT}/v2.0"));
        assert!(person(&other_issuer, LOGIN, APP, "n1", 100).is_none());
        let mut consumer = claims.clone();
        consumer["tid"] = json!(CONSUMER_TENANT);
        consumer["iss"] = json!(format!("{LOGIN}/{CONSUMER_TENANT}/v2.0"));
        assert!(person(&consumer, LOGIN, APP, "n1", 100).is_none());
        let token = format!("x.{}.y", URL_SAFE_NO_PAD.encode(claims.to_string()));
        assert_eq!(claims_of(&token), Some(claims));
    }

    #[test]
    fn the_nonce_and_the_challenge_differ() {
        let v = "a".repeat(43);
        assert_ne!(nonce_of(&v), challenge_of(&v));
        assert_eq!(challenge_of(&v).len(), 43);
    }
}
