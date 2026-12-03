//! Tokens a connector keeps (ADR 0031): what they are, and how a connector asks the server's
//! vault for them. The vault itself (encryption, storage, locks) is the server's; a connector only
//! sees this interface, bound to the connection it works for.
//!
//! Owns: `Secret`, `Tokens`, `Held`, `Refresh`, `TokenStore`.
//! Not allowed: printing, serializing or logging a secret. `Secret` has no `Display` and no
//! `Serialize`, and its `Debug` says `[redacted]`.
use crate::{ConnectionRef, Result};
use async_trait::async_trait;
use serde::Deserialize;

/// A token or other secret value. Read it with `expose`, only where it is sent.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Secret(value.into())
    }

    /// The value, to put in a request.
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

impl Drop for Secret {
    /// Overwrite the bytes before they are freed.
    fn drop(&mut self) {
        // SAFETY: zeros are valid UTF-8, and the string is dropped right after.
        unsafe { self.0.as_bytes_mut() }.fill(0);
    }
}

/// What a provider handed over for one connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub access: Secret,
    pub refresh: Option<Secret>,
    /// When the access token stops working (ms since the epoch, on the server's clock).
    pub expires_at_ms: Option<i64>,
}

impl Tokens {
    /// Whether the access token should be refreshed before use: it ends within `margin_ms`.
    pub fn ending(&self, now_ms: i64, margin_ms: i64) -> bool {
        self.expires_at_ms
            .is_some_and(|at| at - margin_ms <= now_ms)
    }
}

/// Tokens as the vault holds them, with the generation that changes at each write.
#[derive(Clone, Debug)]
pub struct Held {
    pub tokens: Tokens,
    pub generation: i64,
}

/// A connector's way to swap a refresh token for new tokens.
#[async_trait]
pub trait Refresh: Send + Sync {
    /// `Revoked` when the provider no longer accepts the grant.
    async fn refresh(&self, old: &Tokens) -> Result<Tokens>;
}

/// The vault, as a connector sees it.
#[async_trait]
pub trait TokenStore: Send + Sync {
    /// The tokens of `c` (`Revoked` when it has none). `c.local_id` names the connection.
    async fn read(&self, c: &ConnectionRef) -> Result<Held>;
    /// New tokens for `c`, made once however many ask at the same moment: when the generation
    /// stored is no longer `stale`, someone refreshed already and those tokens are answered;
    /// otherwise `how` is asked and what it gives is stored. A refused grant erases the tokens.
    async fn refresh(&self, c: &ConnectionRef, stale: i64, how: &dyn Refresh) -> Result<Held>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_never_prints() {
        let t = Tokens {
            access: Secret::new("glpat-very-secret"),
            refresh: Some(Secret::new("refresh-secret")),
            expires_at_ms: Some(10),
        };
        let shown = format!("{t:?}");
        assert!(!shown.contains("secret"), "{shown}");
        assert!(shown.contains("[redacted]"));
        assert!(t.ending(5, 5) && !t.ending(4, 5));
    }
}
