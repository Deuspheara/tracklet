//! The checks that refuse an unsafe server before anything listens.
//!
//! Owns: `Config::validate`, `is_loopback_bind`. Must not: read the environment.
use super::*;
use std::net::ToSocketAddrs;

impl Config {
    /// Refuse settings that would run an unsafe server. Called before anything listens.
    pub fn validate(&self) -> Result<(), String> {
        if self.dev_auth && !self.dev_auth_allow_public_bind && !is_loopback_bind(&self.bind_addr) {
            return Err(format!(
                "refusing to start: DEV_AUTH signs anyone in without a password and BIND_ADDR={} \
                 is reachable from other machines. Unset DEV_AUTH, or set BIND_ADDR=127.0.0.1:<port>. \
                 Only when the port is not reachable from outside (a container published on the \
                 host's loopback) set DEV_AUTH_ALLOW_PUBLIC_BIND=1.",
                self.bind_addr
            ));
        }
        if let Some(apns) = &self.apns
            && (apns.key_id.is_empty() || apns.team_id.is_empty())
        {
            return Err("APNS_KEY needs APNS_KEY_ID and APNS_TEAM_ID".into());
        }
        if self
            .support_email
            .as_deref()
            .is_some_and(|mail| crate::auth::normalize_email(mail).is_none())
        {
            return Err("SUPPORT_EMAIL is not an address".into());
        }
        if let Some(inbound) = &self.inbound_mail {
            inbound.check()?;
        }
        if let Some(review) = &self.review {
            review.check()?;
        }
        if let crate::billing::BillingConfig::Invalid(why) = self.billing {
            return Err(why.into());
        }
        if let Some(app) = &self.github_app {
            let set = [
                &app.app_id,
                &app.slug,
                &app.private_key,
                &app.webhook_secret,
                &app.client_id,
                &app.client_secret,
            ];
            if set.iter().any(|v| v.is_empty()) {
                return Err("set all six GITHUB_APP_ settings (the key in base64), or none".into());
            }
        }
        if let Some(reports) = &self.error_reports {
            reports.check()?;
        }
        if let Some(why) = &self.vault_problem {
            return Err(why.clone());
        }
        if let Some(why) = &self.web_dsn_problem {
            return Err(why.clone());
        }
        self.check_gitlab()?;
        self.check_smtp()?;
        if self
            .secret_key
            .as_ref()
            .is_some_and(|k| k.len() < MIN_SECRET_KEY)
        {
            return Err(format!(
                "SECRET_KEY is too short: use at least {MIN_SECRET_KEY} random characters \
                 (openssl rand -hex 32)"
            ));
        }
        if self.webhook_bind_addr.as_ref() == Some(&self.bind_addr) {
            return Err("WEBHOOK_BIND_ADDR must differ from BIND_ADDR".into());
        }
        self.smtp
            .from
            .parse::<lettre::message::Mailbox>()
            .map_err(|e| format!("SMTP_FROM is not an address: {e}"))?;
        // Cookies and mailed links are built from it: a server that forgot it would send the
        // session cookie without `Secure`.
        if !self.dev_auth && !self.public_url.starts_with("https://") {
            return Err(format!(
                "refusing to start: PUBLIC_URL={} must be this server's https address. Set \
                 PUBLIC_URL, or DEV_AUTH=1 for a development server.",
                self.public_url
            ));
        }
        Ok(())
    }

    /// GitLab keeps tokens: both client settings or neither, the vault, and instance addresses.
    fn check_gitlab(&self) -> Result<(), String> {
        if let Some(gitlab) = &self.gitlab {
            // Neither is GitLab with tokens only.
            if gitlab.client_id.is_empty() != gitlab.client_secret.is_empty() {
                return Err(
                    "set both GITLAB_CLIENT_ID and GITLAB_CLIENT_SECRET, or neither".into(),
                );
            }
            if self.vault_keys.is_none() || self.secret_key.is_none() {
                return Err(
                    "GitLab keeps tokens: set TOKEN_VAULT_KEYS_FILE and SECRET_KEY too".into(),
                );
            }
            for (name, url) in [
                ("GITLAB_URL", Some(&gitlab.url)),
                ("GITLAB_TOKEN_URL", gitlab.token_url.as_ref()),
            ] {
                let Some(url) = url else { continue };
                let parsed = url::Url::parse(url).ok();
                if !parsed
                    .is_some_and(|u| matches!(u.scheme(), "https" | "http") && u.path() == "/")
                {
                    return Err(format!(
                        "{name} must be the instance's address, such as https://gitlab.com"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Each mail server: both credentials or neither, never sent unencrypted.
    fn check_smtp(&self) -> Result<(), String> {
        let servers = [
            ("SMTP", Some(&self.smtp)),
            ("SMTP_FALLBACK", self.smtp_fallback.as_ref()),
        ];
        for (prefix, server) in servers {
            let Some(server) = server else { continue };
            if server.username.is_some() != server.password.is_some() {
                return Err(format!(
                    "set both {prefix}_USERNAME and {prefix}_PASSWORD, or neither"
                ));
            }
            if server.tls == SmtpTls::None && server.username.is_some() {
                return Err(format!(
                    "refusing to send the SMTP password unencrypted: remove {prefix}_TLS=none"
                ));
            }
        }
        Ok(())
    }
}

/// Every address `bind` stands for is a loopback address (unresolvable: not loopback).
pub fn is_loopback_bind(bind: &str) -> bool {
    bind.to_socket_addrs().is_ok_and(|addrs| {
        let all: Vec<_> = addrs.collect();
        !all.is_empty() && all.iter().all(|a| a.ip().to_canonical().is_loopback())
    })
}
