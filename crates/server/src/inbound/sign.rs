//! The provider's signature on a mail.
//!
//! Owns: computing and checking it. Not allowed: routes, or reading the mail.
use crate::config::InboundMailConfig;
use axum::http::HeaderMap;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// How far a request's timestamp may be from the server's clock.
const WINDOW_SECS: i64 = 5 * 60;

/// The MAC of `{timestamp}.{recipient}.{raw mail}`.
fn keyed(secret: &str, timestamp: &str, recipient: &str, raw: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(recipient.as_bytes());
    mac.update(b".");
    mac.update(raw);
    mac
}

/// The signature a provider sends for `raw` to `recipient` at `timestamp`.
pub fn signature(secret: &str, timestamp: &str, recipient: &str, raw: &[u8]) -> String {
    keyed(secret, timestamp, recipient, raw)
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// Whether the request is the provider's, at `now`.
pub(super) fn signed(
    cfg: &InboundMailConfig,
    headers: &HeaderMap,
    raw: &[u8],
    now: i64,
) -> Result<(), &'static str> {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let (Some(timestamp), Some(recipient), Some(sent)) = (
        text("x-tracklet-timestamp"),
        text("x-tracklet-recipient"),
        text("x-tracklet-signature"),
    ) else {
        return Err("the request is not signed");
    };
    let at = timestamp
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| timestamp.parse::<i64>().ok())
        .flatten()
        .filter(|_| (1..=12).contains(&timestamp.len()))
        .ok_or("the request's time is not a time")?;
    if (now - at).abs() > WINDOW_SECS {
        return Err("the request is too old or from the future");
    }
    let given = from_hex(sent).ok_or("the signature is not hexadecimal")?;
    // `verify_slice` compares in constant time.
    keyed(&cfg.secret, timestamp, recipient, raw)
        .verify_slice(&given)
        .map_err(|_| "the signature does not match")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> InboundMailConfig {
        InboundMailConfig {
            domain: "in.tracklet.test".into(),
            secret: "s".repeat(40),
            authserv: "mx.inbound.test".into(),
        }
    }

    #[test]
    fn signed_requires_a_fresh_matching_signature() {
        let c = cfg();
        let raw = b"From: a@b.test\r\n\r\nHi";
        let at = 1_800_000_000;
        let headers = |ts: i64, to: &str, sig: &str| {
            let mut h = HeaderMap::new();
            h.insert("x-tracklet-timestamp", ts.to_string().parse().unwrap());
            h.insert("x-tracklet-recipient", to.parse().unwrap());
            h.insert("x-tracklet-signature", sig.parse().unwrap());
            h
        };
        let good = signature(&c.secret, &at.to_string(), "eng@in.tracklet.test", raw);
        assert_eq!(
            signed(
                &c,
                &headers(at, "eng@in.tracklet.test", &good),
                raw,
                at + 10
            ),
            Ok(())
        );
        // Another recipient, other bytes, another secret, too old.
        assert!(signed(&c, &headers(at, "ops@in.tracklet.test", &good), raw, at).is_err());
        assert!(
            signed(
                &c,
                &headers(at, "eng@in.tracklet.test", &good),
                b"other",
                at
            )
            .is_err()
        );
        let other = signature(
            "another secret",
            &at.to_string(),
            "eng@in.tracklet.test",
            raw,
        );
        assert!(signed(&c, &headers(at, "eng@in.tracklet.test", &other), raw, at).is_err());
        assert!(
            signed(
                &c,
                &headers(at, "eng@in.tracklet.test", &good),
                raw,
                at + WINDOW_SECS + 1
            )
            .is_err()
        );
        assert!(signed(&c, &HeaderMap::new(), raw, at).is_err());
    }
}
