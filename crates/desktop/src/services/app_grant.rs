//! Signing in through the browser (passkeys): the app keeps a secret, the browser page gets its
//! hash, and the one-time code that comes back by `tracklet://signin/<code>` is worth nothing
//! without that secret (PKCE, RFC 7636 and RFC 8252).
//!
//! Owns: `new_verifier`, `challenge`, `page_url`, `is_grant_code`. Pure but for the random bytes.
//! Not allowed: gpui, network.
#[cfg(not(target_family = "wasm"))]
use base64::Engine as _;
#[cfg(not(target_family = "wasm"))]
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
#[cfg(not(target_family = "wasm"))]
use sha2::{Digest as _, Sha256};

/// Longest code taken from a link.
const MAX_CODE_LEN: usize = 256;

/// A new secret, kept in memory until the browser comes back.
#[cfg(not(target_family = "wasm"))]
pub fn new_verifier() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

/// What the browser is given of `verifier`.
#[cfg(not(target_family = "wasm"))]
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The page that signs the person in and sends the code back.
#[cfg(not(target_family = "wasm"))]
pub fn page_url(server: &str, verifier: &str) -> String {
    format!("{server}/app/connect-mac?challenge={}", challenge(verifier))
}

/// The web build is signed in by its own page: it never offers this.
#[cfg(target_family = "wasm")]
pub fn new_verifier() -> String {
    String::new()
}

#[cfg(target_family = "wasm")]
pub fn page_url(server: &str, _verifier: &str) -> String {
    server.into()
}

/// A one-time code as the server writes it: URL-safe base64, possibly with a prefix.
pub fn is_grant_code(s: &str) -> bool {
    (16..=MAX_CODE_LEN).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_challenge_is_the_one_of_rfc_7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(new_verifier().len(), 43);
        assert_ne!(new_verifier(), new_verifier());
    }
}
