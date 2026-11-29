//! The webhook secret: derived, never stored, and the check of a delivery's signature.
//!
//! Owns: `webhook_secret`, `new_salt`, `verify`. The secret is an HMAC of the server's
//! `SECRET_KEY` over the workspace, its hook id and a random salt kept in the database, so neither
//! the database nor the key alone yields it, and a new salt makes a new secret.
//! Not allowed: IO, logging a secret.
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use uuid::Uuid;

/// Prefix that says what the string is when it turns up somewhere.
const PREFIX: &str = "ghwh_";

fn mac(key: &[u8]) -> Hmac<Sha256> {
    Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes any key length")
}

/// 32 random bytes.
pub fn new_salt() -> Vec<u8> {
    [*Uuid::new_v4().as_bytes(), *Uuid::new_v4().as_bytes()].concat()
}

fn hex_of(m: Hmac<Sha256>) -> String {
    m.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A secret of one hook: `tag` keeps the kinds of hooks apart, `prefix` names the string.
pub(crate) fn derive(
    prefix: &str,
    tag: &[u8],
    server_key: &str,
    ws: Uuid,
    hook: Uuid,
    salt: &[u8],
) -> String {
    let mut m = mac(server_key.as_bytes());
    m.update(tag);
    m.update(ws.as_bytes());
    m.update(hook.as_bytes());
    m.update(salt);
    format!("{prefix}{}", hex_of(m))
}

/// The signature header of `body` under `secret`: `sha256=<hex>`.
pub(crate) fn sign(secret: &str, body: &[u8]) -> String {
    let mut m = mac(secret.as_bytes());
    m.update(body);
    format!("sha256={}", hex_of(m))
}

/// The secret GitHub signs deliveries of hook `hook` with.
pub fn webhook_secret(server_key: &str, ws: Uuid, hook: Uuid, salt: &[u8]) -> String {
    let tag = b"tracklet.github.webhook.v1";
    derive(PREFIX, tag, server_key, ws, hook, salt)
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

/// Whether `header` (`X-Hub-Signature-256: sha256=<hex>`) is the HMAC-SHA256 of `body` under
/// `secret`. The comparison takes the same time whatever the header says.
pub fn verify(secret: &str, body: &[u8], header: &str) -> bool {
    let Some(sent) = header.strip_prefix("sha256=").and_then(unhex) else {
        return false;
    };
    let mut m = mac(secret.as_bytes());
    m.update(body);
    m.verify_slice(&sent).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of GitHub's documentation ("Validating webhook deliveries").
    #[test]
    fn accepts_githubs_published_example() {
        let good = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";
        let secret = "It's a Secret to Everybody";
        assert!(verify(secret, b"Hello, World!", good));
        assert_eq!(sign(secret, b"Hello, World!"), good);
        assert!(!verify(secret, b"Hello, World?", good));
        assert!(!verify("another", b"Hello, World!", good));
    }

    #[test]
    fn refuses_anything_that_is_not_a_full_sha256_signature() {
        let body = b"{}";
        for bad in [
            "",
            "sha256=",
            "sha1=757107ea0eb2509fc211221cce984b8a37570b6d",
            "757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17",
            "sha256=7571",
            "sha256=zz7107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17",
        ] {
            assert!(!verify("s", body, bad), "{bad}");
        }
    }

    #[test]
    fn each_workspace_hook_and_salt_has_its_own_secret() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let salt = new_salt();
        let key = "k".repeat(32);
        let s = webhook_secret(&key, a, b, &salt);
        assert_eq!(s, webhook_secret(&key, a, b, &salt));
        assert!(s.starts_with(PREFIX) && s.len() == PREFIX.len() + 64);
        assert_ne!(s, webhook_secret(&key, b, b, &salt));
        assert_ne!(s, webhook_secret(&key, a, a, &salt));
        assert_ne!(s, webhook_secret(&key, a, b, &new_salt()));
        assert_ne!(s, webhook_secret(&"j".repeat(32), a, b, &salt));
    }
}
