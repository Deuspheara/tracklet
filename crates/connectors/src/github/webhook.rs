//! The app's deliveries: one secret signs them all; the installation they concern is read only
//! after the signature has been checked.
//!
//! Owns: `verify`, `sign`, `meaning`, `STORED`.
//! Not allowed: reading anything of a body whose signature is wrong.
use crate::*;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

fn mac(secret: &str, body: &[u8]) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key length");
    mac.update(body);
    mac
}

/// The `X-Hub-Signature-256` of `body` under `secret`.
pub fn sign(secret: &str, body: &[u8]) -> String {
    let hex: String = mac(secret, body)
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256={hex}")
}

fn unhex(s: &str) -> Option<[u8; 32]> {
    let b = s.as_bytes();
    if b.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, &[high, low]) in b.as_chunks::<2>().0.iter().enumerate() {
        let digit = |c: u8| (c as char).to_digit(16);
        out[i] = (digit(high)? * 16 + digit(low)?) as u8;
    }
    Some(out)
}

/// The events kept to be applied.
pub const STORED: [&str; 2] = ["pull_request", "push"];

/// What a verified delivery asks of its connection.
pub fn meaning(event: &ConnectorEvent) -> Meaning {
    match (event.kind.as_str(), event.action.as_deref()) {
        ("installation", Some("deleted" | "suspend")) => Meaning::Revoke,
        ("installation", Some("unsuspend")) => Meaning::Restore,
        (kind, _) if STORED.contains(&kind) => Meaning::Store,
        _ => Meaning::Ignore,
    }
}

pub(crate) fn verify(
    secret: &str,
    kind: &str,
    signature: &str,
    body: &[u8],
) -> Result<ConnectorEvent> {
    let wrong = || ConnectorError::Refused("the signature does not match".into());
    let sent = signature
        .strip_prefix("sha256=")
        .and_then(unhex)
        .ok_or_else(wrong)?;
    // Compared in the same time whatever was sent.
    mac(secret, body).verify_slice(&sent).map_err(|_| wrong())?;
    let kind_ok = !kind.is_empty()
        && kind.len() <= 60
        && kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    if !kind_ok {
        return Err(ConnectorError::Invalid("not an event name".into()));
    }
    let payload: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| ConnectorError::Invalid("the delivery is not JSON".into()))?;
    Ok(ConnectorEvent {
        kind: kind.to_string(),
        action: payload["action"]
            .as_str()
            .map(|a| a.chars().take(60).collect()),
        external_id: payload["installation"]["id"]
            .as_u64()
            .map(|id| id.to_string()),
        local_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivery_names_its_installation_only_when_signed() {
        let body = br#"{"action":"opened","installation":{"id":42}}"#;
        let event = verify("secret", "pull_request", &sign("secret", body), body).unwrap();
        assert_eq!(event.external_id.as_deref(), Some("42"));
        assert_eq!(event.action.as_deref(), Some("opened"));
        for signature in [sign("other", body), "sha256=00".into(), String::new()] {
            let refused = verify("secret", "pull_request", &signature, body);
            assert!(
                matches!(refused, Err(ConnectorError::Refused(_))),
                "{signature}"
            );
        }
        let changed = br#"{"action":"opened","installation":{"id":43}}"#;
        assert!(verify("secret", "pull_request", &sign("secret", body), changed).is_err());
        assert!(verify("secret", "Bad Name", &sign("secret", body), body).is_err());
        assert!(verify("secret", "ping", &sign("secret", b"x"), b"x").is_err());
    }
}
