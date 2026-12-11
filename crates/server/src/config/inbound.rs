//! Issues from email (`INBOUND_*`).
//!
//! Owns: `InboundMailConfig`, its reading and its check. Must not: receive mail (see `inbound`).
/// Issues from email (`inbound`): the domain of the teams' addresses, the secret the mail
/// provider signs each forwarded mail with, and the name the receiving mail server writes in its
/// `Authentication-Results` header. All three, or the feature is off.
#[derive(Clone)]
pub struct InboundMailConfig {
    /// Lowercase, such as `in.tracklet.example`.
    pub domain: String,
    pub secret: String,
    /// Lowercase.
    pub authserv: String,
}

/// The secret stays out of logs.
impl std::fmt::Debug for InboundMailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InboundMailConfig")
            .field("domain", &self.domain)
            .field("authserv", &self.authserv)
            .finish_non_exhaustive()
    }
}

impl InboundMailConfig {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> Option<InboundMailConfig> {
        let parts = [
            "INBOUND_DOMAIN",
            "INBOUND_MAIL_SECRET",
            "INBOUND_MAIL_AUTHSERV",
        ]
        .map(var);
        parts.iter().any(Option::is_some).then(|| {
            let [domain, secret, authserv] = parts.map(Option::unwrap_or_default);
            InboundMailConfig {
                domain: domain.trim().trim_end_matches('.').to_ascii_lowercase(),
                secret: secret.trim().to_string(),
                authserv: authserv.trim().to_ascii_lowercase(),
            }
        })
    }

    pub(super) fn check(&self) -> Result<(), String> {
        let name = |d: &str| {
            d.contains('.')
                && d.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        };
        if !name(&self.domain) {
            return Err("INBOUND_DOMAIN must be a domain name, such as in.tracklet.example".into());
        }
        if self.secret.len() < 32 {
            return Err("INBOUND_MAIL_SECRET must be at least 32 characters".into());
        }
        if self.authserv.is_empty() || self.authserv.contains(char::is_whitespace) {
            return Err("INBOUND_MAIL_AUTHSERV must be the receiving mail server's name".into());
        }
        Ok(())
    }
}
