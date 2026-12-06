//! The Bot Connector's token on each request from Teams (Microsoft's "Authenticate requests from
//! the Bot Connector service to your bot"): a JWT signed RS256 by one of the keys the Bot
//! Connector's OpenID metadata names, issued by `https://api.botframework.com`, for this bot's
//! app id, not expired (five minutes' leeway), whose `serviceurl` claim is the activity's
//! `serviceUrl`, and whose key is endorsed for the activity's channel (`msteams`).
//!
//! Keys are read from the metadata's `jwks_uri` (on the metadata's own host), kept, and read again
//! after a day, or when a token names a key not seen, at most once a minute.
//!
//! Owns: `Teams::verify`, `Verified`, `Refusal`, `KeyCache`, `SKEW_SECS`.
//! Not allowed: taking another algorithm than RS256, or a key from anywhere but the metadata.
use super::{CHANNEL_ID, ISSUER, Teams};
use crate::gitlab::http::now_ms;
use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use std::collections::HashMap;

/// Leeway on a token's times, either way.
pub const SKEW_SECS: i64 = 5 * 60;
/// Keys are read again after this long.
const KEYS_KEPT_MS: i64 = 24 * 60 * 60 * 1000;
/// A token naming an unknown key reads the keys again, at most this often.
const UNKNOWN_KEY_WAIT_MS: i64 = 60 * 1000;
/// Longest token taken.
const MAX_TOKEN: usize = 16 * 1024;

/// Why a request's token was refused.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the request carries no Bot Connector token")]
    Unsigned,
    #[error("the token is not a JWT this bot takes")]
    Malformed,
    #[error("the token's signature does not hold")]
    BadSignature,
    #[error("the token was not issued by the Bot Connector")]
    Issuer,
    #[error("the token is for another bot")]
    Audience,
    #[error("the token has expired or is not valid yet")]
    Expired,
    #[error("the token is for another service address")]
    ServiceUrl,
    #[error("the token's key is not endorsed for Teams")]
    Endorsement,
    /// The keys could not be read: nothing can be checked now.
    #[error("the Bot Connector's keys could not be read")]
    Unavailable,
}

/// What a token that held says, to compare with the activity it came with.
#[derive(Debug)]
pub struct Verified {
    pub service_url: String,
    endorsements: Vec<String>,
}

impl Verified {
    /// The activity is Teams', from the address the token names.
    pub fn fits(&self, activity: &Value) -> Result<(), Refusal> {
        let channel = activity["channelId"].as_str().unwrap_or_default();
        if channel != CHANNEL_ID || !self.endorsements.iter().any(|e| e == channel) {
            return Err(Refusal::Endorsement);
        }
        let sent = activity["serviceUrl"].as_str().unwrap_or_default();
        if sent.is_empty() || sent.trim_end_matches('/') != self.service_url.trim_end_matches('/') {
            return Err(Refusal::ServiceUrl);
        }
        Ok(())
    }
}

#[derive(Clone)]
struct Key {
    n: Vec<u8>,
    e: Vec<u8>,
    endorsements: Vec<String>,
}

#[derive(Default)]
struct Cached {
    keys: HashMap<String, Key>,
    /// When the keys were read (ms); 0: never.
    fetched: i64,
    /// When they were last tried (ms).
    tried: i64,
}

/// The Bot Connector's signing keys, as last read. One reading at a time.
#[derive(Default)]
pub struct KeyCache {
    inner: tokio::sync::Mutex<Cached>,
}

fn decode(part: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(part).ok()
}

fn json_part(part: &str) -> Option<Value> {
    serde_json::from_slice(&decode(part)?).ok()
}

/// A big-endian number as RSA's components want it: without leading zeros.
fn unsigned(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let start = bytes.iter().position(|b| *b != 0)?;
    Some(bytes[start..].to_vec())
}

/// The keys of a JWKS document: RSA ones with a key id.
fn keys_of(doc: &Value) -> HashMap<String, Key> {
    let mut found = HashMap::new();
    for k in doc["keys"].as_array().into_iter().flatten().take(100) {
        if k["kty"].as_str() != Some("RSA") {
            continue;
        }
        let (Some(kid), Some(n), Some(e)) = (k["kid"].as_str(), k["n"].as_str(), k["e"].as_str())
        else {
            continue;
        };
        let (Some(n), Some(e)) = (decode(n).and_then(unsigned), decode(e).and_then(unsigned))
        else {
            continue;
        };
        let endorsements = k["endorsements"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e.as_str().map(str::to_string))
            .collect();
        found.insert(kid.to_string(), Key { n, e, endorsements });
    }
    found
}

/// The claims hold for this bot at `now` (seconds).
fn check_claims(claims: &Value, app_id: &str, now: i64) -> Result<String, Refusal> {
    if claims["iss"].as_str() != Some(ISSUER) {
        return Err(Refusal::Issuer);
    }
    let aud_ok = claims["aud"]
        .as_str()
        .is_some_and(|a| a.eq_ignore_ascii_case(app_id));
    if !aud_ok {
        return Err(Refusal::Audience);
    }
    let Some(exp) = claims["exp"].as_i64() else {
        return Err(Refusal::Expired);
    };
    if exp + SKEW_SECS < now {
        return Err(Refusal::Expired);
    }
    if claims["nbf"]
        .as_i64()
        .is_some_and(|nbf| nbf - SKEW_SECS > now)
    {
        return Err(Refusal::Expired);
    }
    // Microsoft's libraries read it in lower case; either spelling is the same claim.
    claims["serviceurl"]
        .as_str()
        .or(claims["serviceUrl"].as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or(Refusal::ServiceUrl)
}

impl Teams {
    /// Check the `Authorization` header of a request at `now` (seconds). The activity must then
    /// fit what it says (`Verified::fits`).
    pub async fn verify(&self, authorization: Option<&str>, now: i64) -> Result<Verified, Refusal> {
        let token = authorization
            .and_then(|a| {
                a.strip_prefix("Bearer ")
                    .or_else(|| a.strip_prefix("bearer "))
            })
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or(Refusal::Unsigned)?;
        if token.len() > MAX_TOKEN {
            return Err(Refusal::Malformed);
        }
        let parts: Vec<&str> = token.split('.').collect();
        let [head, body, signature] = parts.as_slice() else {
            return Err(Refusal::Malformed);
        };
        let header = json_part(head).ok_or(Refusal::Malformed)?;
        // RS256 only: a token cannot choose a weaker check (`none`, HMAC with a public key).
        if header["alg"].as_str() != Some("RS256") {
            return Err(Refusal::Malformed);
        }
        let kid = header["kid"]
            .as_str()
            .filter(|k| !k.is_empty() && k.len() <= 200)
            .ok_or(Refusal::Malformed)?;
        let signature = decode(signature).ok_or(Refusal::Malformed)?;
        let key = self.key(kid).await?.ok_or(Refusal::BadSignature)?;
        let signed = &token.as_bytes()[..head.len() + 1 + body.len()];
        RsaPublicKeyComponents {
            n: &key.n,
            e: &key.e,
        }
        .verify(&RSA_PKCS1_2048_8192_SHA256, signed, &signature)
        .map_err(|_| Refusal::BadSignature)?;
        let claims = json_part(body).ok_or(Refusal::Malformed)?;
        let service_url = check_claims(&claims, &self.settings.app_id, now)?;
        Ok(Verified {
            service_url,
            endorsements: key.endorsements,
        })
    }

    /// The key `kid`, reading the keys again when they are old, or when it is not among them
    /// and they were not just read.
    async fn key(&self, kid: &str) -> Result<Option<Key>, Refusal> {
        let mut cache = self.keys.inner.lock().await;
        let now = now_ms();
        let stale = now - cache.fetched > KEYS_KEPT_MS;
        let unknown = !cache.keys.contains_key(kid) && now - cache.tried > UNKNOWN_KEY_WAIT_MS;
        if stale || unknown {
            cache.tried = now;
            match self.read_keys().await {
                Ok(keys) => {
                    cache.keys = keys;
                    cache.fetched = now;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "the Bot Connector's keys could not be read");
                    // Keys a day old still check a token better than none; no keys check nothing.
                    if cache.keys.is_empty() {
                        return Err(Refusal::Unavailable);
                    }
                }
            }
        }
        Ok(cache.keys.get(kid).cloned())
    }

    /// The metadata, then the keys it names, on its own host.
    async fn read_keys(&self) -> crate::Result<HashMap<String, Key>> {
        let s = &self.settings;
        let meta = self.get_json(&s.openid_url).await?;
        let jwks = meta["jwks_uri"]
            .as_str()
            .and_then(|u| url::Url::parse(u).ok())
            .ok_or_else(|| crate::ConnectorError::Invalid("no jwks_uri".into()))?;
        let home = url::Url::parse(&s.openid_url)
            .map_err(|_| crate::ConnectorError::Invalid("the metadata's address".into()))?;
        let same_host = jwks.host_str() == home.host_str() && jwks.port() == home.port();
        if !same_host || (jwks.scheme() != "https" && !s.stand_in) {
            return Err(crate::ConnectorError::Invalid(
                "the keys are not on the metadata's host".into(),
            ));
        }
        let doc = self.get_json(jwks.as_str()).await?;
        let keys = keys_of(&doc);
        if keys.is_empty() {
            return Err(crate::ConnectorError::Invalid("no RSA key".into()));
        }
        Ok(keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claims_must_be_the_bot_connectors_for_this_bot_and_fresh() {
        let app = "00000000-0000-0000-0000-0000000000aa";
        let good = json!({
            "iss": ISSUER, "aud": app, "exp": 1_000, "nbf": 0,
            "serviceurl": "https://smba.trafficmanager.net/emea/",
        });
        assert_eq!(
            check_claims(&good, app, 900).as_deref(),
            Ok("https://smba.trafficmanager.net/emea/")
        );
        // Five minutes' leeway on either side.
        assert!(check_claims(&good, app, 1_000 + SKEW_SECS).is_ok());
        assert_eq!(
            check_claims(&good, app, 1_001 + SKEW_SECS),
            Err(Refusal::Expired)
        );
        let with = |k: &str, v: Value| {
            let mut c = good.clone();
            c[k] = v;
            c
        };
        assert_eq!(
            check_claims(&with("iss", json!("https://sts.windows.net/x/")), app, 900),
            Err(Refusal::Issuer)
        );
        assert_eq!(
            check_claims(&with("aud", json!("someone-else")), app, 900),
            Err(Refusal::Audience)
        );
        assert_eq!(
            check_claims(&with("nbf", json!(900 + SKEW_SECS + 1)), app, 900),
            Err(Refusal::Expired)
        );
        assert_eq!(
            check_claims(&with("exp", Value::Null), app, 900),
            Err(Refusal::Expired)
        );
        assert_eq!(
            check_claims(&with("serviceurl", Value::Null), app, 900),
            Err(Refusal::ServiceUrl)
        );
    }

    #[test]
    fn the_activity_must_be_teams_from_the_tokens_address() {
        let v = Verified {
            service_url: "https://smba.trafficmanager.net/emea/".into(),
            endorsements: vec!["msteams".into()],
        };
        let act = |channel: &str, url: &str| json!({"channelId": channel, "serviceUrl": url});
        assert!(
            v.fits(&act("msteams", "https://smba.trafficmanager.net/emea"))
                .is_ok()
        );
        assert_eq!(
            v.fits(&act("msteams", "https://evil.example/")),
            Err(Refusal::ServiceUrl)
        );
        assert_eq!(
            v.fits(&act("slack", "https://smba.trafficmanager.net/emea/")),
            Err(Refusal::Endorsement)
        );
        let unendorsed = Verified {
            endorsements: vec!["skype".into()],
            ..v
        };
        assert_eq!(
            unendorsed.fits(&act("msteams", "https://smba.trafficmanager.net/emea/")),
            Err(Refusal::Endorsement)
        );
    }

    #[test]
    fn only_rsa_keys_with_ids_are_kept() {
        let doc = json!({"keys": [
            {"kty": "RSA", "kid": "a", "n": "AQAB", "e": "AQAB", "endorsements": ["msteams"]},
            {"kty": "EC", "kid": "b", "x": "AQAB"},
            {"kty": "RSA", "n": "AQAB", "e": "AQAB"},
        ]});
        let keys = keys_of(&doc);
        assert_eq!(keys.len(), 1);
        assert_eq!(keys["a"].endorsements, vec!["msteams".to_string()]);
    }
}
