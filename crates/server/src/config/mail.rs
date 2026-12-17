//! Outgoing mail (`SMTP_*`, and `SMTP_FALLBACK_*` for a second server).
//!
//! Owns: `SmtpConfig`, `SmtpTls`, how the connection is protected by default. Must not: send mail
//! (see `notify_mail`).
use super::vars::parse_num;
use std::path::PathBuf;

/// How the connection to the mail server is protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmtpTls {
    /// Plain connection upgraded with STARTTLS; fails when the server does not offer it.
    StartTls,
    /// TLS from the first byte (port 465).
    Implicit,
    /// No encryption: only for a local catcher such as mailpit.
    None,
}

#[derive(Clone, Debug)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub tls: SmtpTls,
    pub username: Option<String>,
    pub password: Option<String>,
    /// `From:` of every mail, e.g. `Tracklet <no-reply@example.com>`.
    pub from: String,
    /// Extra PEM root certificate of a mail server with a private certificate.
    pub ca_file: Option<PathBuf>,
}

pub const DEFAULT_MAIL_FROM: &str = "Tracklet <no-reply@tracklet.local>";

impl SmtpConfig {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> SmtpConfig {
        let smtp_port: u16 = parse_num(var("SMTP_PORT"), 1025);
        SmtpConfig {
            host: var("SMTP_HOST").unwrap_or_else(|| "localhost".into()),
            port: smtp_port,
            tls: match var("SMTP_TLS").as_deref() {
                Some("starttls") => SmtpTls::StartTls,
                Some("tls") => SmtpTls::Implicit,
                Some("none") => SmtpTls::None,
                // `auto` and anything else: the port says it; unknown ports stay encrypted.
                _ => match smtp_port {
                    465 => SmtpTls::Implicit,
                    25 | 1025
                        if var("SMTP_USERNAME").is_none()
                            && is_local_mail_host(var("SMTP_HOST").as_deref()) =>
                    {
                        SmtpTls::None
                    }
                    _ => SmtpTls::StartTls,
                },
            },
            username: var("SMTP_USERNAME"),
            password: var("SMTP_PASSWORD"),
            from: var("SMTP_FROM").unwrap_or_else(|| DEFAULT_MAIL_FROM.into()),
            ca_file: var("SMTP_CA_FILE").map(PathBuf::from),
        }
    }
}

/// The second server, only when `SMTP_FALLBACK_HOST` names one. It takes the settings of the
/// first under `SMTP_FALLBACK_`, port 587 and the first's sender when they are left out.
pub(super) fn fallback(
    var: &impl Fn(&str) -> Option<String>,
    main: &SmtpConfig,
) -> Option<SmtpConfig> {
    var("SMTP_FALLBACK_HOST")?;
    Some(SmtpConfig::read(&|key: &str| {
        let set = var(&key.replacen("SMTP_", "SMTP_FALLBACK_", 1));
        set.or_else(|| match key {
            "SMTP_PORT" => Some("587".into()),
            "SMTP_FROM" => Some(main.from.clone()),
            _ => None,
        })
    }))
}

/// A mail catcher on this machine or on a private container network (a bare host name).
fn is_local_mail_host(host: Option<&str>) -> bool {
    host.is_none_or(|h| h == "127.0.0.1" || h == "::1" || !h.contains('.'))
}
