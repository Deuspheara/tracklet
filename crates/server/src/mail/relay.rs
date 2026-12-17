//! One SMTP server mail leaves through: how it is reached, and who it says the mail is from.
//!
//! Owns: building the transport from an `SmtpConfig` and putting one message on it, within a
//! time limit.
use super::{Mail, SendError};
use crate::config::{SmtpConfig, SmtpTls};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Certificate, Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

/// Longest wait to open the connection. The library applies it to nothing else.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub(super) struct Relay {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Relay {
    pub(super) fn new(cfg: &SmtpConfig) -> anyhow::Result<Relay> {
        let tls = match cfg.tls {
            SmtpTls::None => Tls::None,
            mode => {
                let mut params = TlsParameters::builder(cfg.host.clone());
                if let Some(path) = &cfg.ca_file {
                    let pem = std::fs::read(path).map_err(|e| {
                        anyhow::anyhow!("mail server certificate {}: {e}", path.display())
                    })?;
                    params = params.add_root_certificate(Certificate::from_pem(&pem)?);
                }
                let params = params.build()?;
                if mode == SmtpTls::Implicit {
                    Tls::Wrapper(params)
                } else {
                    Tls::Required(params)
                }
            }
        };
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(cfg.host.clone())
            .port(cfg.port)
            .tls(tls)
            .timeout(Some(CONNECT_TIMEOUT));
        if let (Some(user), Some(password)) = (&cfg.username, &cfg.password) {
            builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
        }
        Ok(Relay {
            transport: builder.build(),
            from: cfg.from.parse()?,
        })
    }

    pub(super) async fn check(&self, limit: Duration) -> anyhow::Result<()> {
        if !within(limit, self.transport.test_connection()).await?? {
            anyhow::bail!("the mail server did not accept the connection");
        }
        Ok(())
    }

    pub(super) async fn send(
        &self,
        to: &str,
        mail: &Mail,
        reply_to: Option<&str>,
        limit: Duration,
    ) -> anyhow::Result<()> {
        let mut builder = Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(None, to.parse()?));
        if let Some(address) = reply_to {
            builder = builder.reply_to(Mailbox::new(None, address.parse()?));
        }
        let message =
            builder
                .subject(mail.subject.clone())
                .multipart(MultiPart::alternative_plain_html(
                    mail.body.clone(),
                    mail.html.clone(),
                ))?;
        within(limit, self.transport.send(message))
            .await?
            .map_err(SendError::from)?;
        Ok(())
    }
}

/// The server may have taken the mail and only failed to say so: the error does not claim that
/// nothing went out.
async fn within<T>(limit: Duration, step: impl Future<Output = T>) -> anyhow::Result<T> {
    tokio::time::timeout(limit, step).await.map_err(|_| {
        anyhow::anyhow!(
            "the mail server did not answer within {} s; the mail may or may not have left",
            limit.as_secs()
        )
    })
}
