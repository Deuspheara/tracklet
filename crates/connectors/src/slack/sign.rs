//! Slack's request signatures: `v0=` and the hex HMAC-SHA256 of `v0:{timestamp}:{body}` under the
//! app's signing secret, with a timestamp at most five minutes from now either way.
//!
//! Owns: `verify`, `signature`, `WINDOW_SECS`.
//! Not allowed: reading the body before the signature holds.
use crate::{ConnectorError, Result};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// How far a request's timestamp may be from the server's clock.
pub const WINDOW_SECS: i64 = 5 * 60;

/// The signature Slack sends for `body` at `timestamp` (also what a stand-in signs with).
pub fn signature(secret: &str, timestamp: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(b"v0:");
    mac.update(timestamp.as_bytes());
    mac.update(b":");
    mac.update(body);
    let bytes = mac.finalize().into_bytes();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("v0={hex}")
}

/// Check a request at `now` (Unix seconds).
pub fn verify(
    secret: &str,
    timestamp: Option<&str>,
    sent: Option<&str>,
    body: &[u8],
    now: i64,
) -> Result<()> {
    let refused = |why: &str| Err(ConnectorError::Refused(why.into()));
    let (Some(timestamp), Some(sent)) = (timestamp, sent) else {
        return refused("the request is not signed");
    };
    let at = timestamp
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| timestamp.parse::<i64>().ok())
        .flatten()
        .filter(|_| (1..=12).contains(&timestamp.len()));
    let Some(at) = at else {
        return refused("the request's time is not a time");
    };
    if (now - at).abs() > WINDOW_SECS {
        return refused("the request is too old or from the future");
    }
    let Some(hex) = sent.strip_prefix("v0=") else {
        return refused("the signature is not of a known version");
    };
    let Some(given) = from_hex(hex) else {
        return refused("the signature is not hexadecimal");
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(b"v0:");
    mac.update(timestamp.as_bytes());
    mac.update(b":");
    mac.update(body);
    // `verify_slice` compares in constant time.
    mac.verify_slice(&given)
        .map_err(|_| ConnectorError::Refused("the signature does not match".into()))
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() != 64 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slacks_own_example_verifies() {
        // From Slack's documentation on verifying requests.
        let secret = "8f742231b10e8888abcd99yyyzzz85a5"; // gitleaks:allow (Slack's published example)
        let body = b"token=xyzz0WbapA4vBCDEFasx0q6G&team_id=T1DC2JH3J&team_domain=testteamnow&channel_id=G8PSS9T3V&channel_name=foobar&user_id=U2CERLKJA&user_name=roadrunner&command=%2Fwebhook-collect&text=&response_url=https%3A%2F%2Fhooks.slack.com%2Fcommands%2FT1DC2JH3J%2F397700885554%2F96rGlfmibIGlgcZRskXaIFfN&trigger_id=398738663015.47445629121.803a0bc887a14d10d2c447fce8b6703c";
        let sent = "v0=a2114d57b48eac39b9ad189dd8316235a7b4a8d21a10bd27519666489c69b503";
        assert_eq!(signature(secret, "1531420618", body), sent);
        verify(
            secret,
            Some("1531420618"),
            Some(sent),
            body,
            1531420618 + 60,
        )
        .unwrap();
    }

    #[test]
    fn anything_else_is_refused() {
        let secret = "s";
        let sent = signature(secret, "1000", b"x");
        assert!(
            verify(
                secret,
                Some("1000"),
                Some(&sent),
                b"x",
                1000 + WINDOW_SECS + 1
            )
            .is_err()
        );
        assert!(
            verify(
                secret,
                Some("1000"),
                Some(&sent),
                b"x",
                1000 - WINDOW_SECS - 1
            )
            .is_err()
        );
        assert!(verify(secret, Some("1000"), Some(&sent), b"y", 1000).is_err());
        assert!(verify("t", Some("1000"), Some(&sent), b"x", 1000).is_err());
        assert!(verify(secret, Some("+1000"), Some(&sent), b"x", 1000).is_err());
        assert!(verify(secret, None, Some(&sent), b"x", 1000).is_err());
        assert!(verify(secret, Some("1000"), Some("v1=00"), b"x", 1000).is_err());
        verify(secret, Some("1000"), Some(&sent), b"x", 1000).unwrap();
    }
}
