//! Outgoing mail over SMTP: STARTTLS or implicit TLS, optional credentials, and the messages the
//! server sends (sign-in code, account deletion code, invitation, test message), each as plain text and HTML
//! (`mail_html`).
//!
//! Owns: `Mailer` and what every mail says. Mails a request causes are in its language (`i18n`,
//! which holds the words); the others are English. Entry points: `Mailer::new` (startup),
//! `Mailer::send`. Not allowed: database access.
use crate::config::{SmtpConfig, SmtpTls};
use crate::i18n::{self, Lang, fill};
pub use crate::mail_error::SendError;
use crate::mail_html::{Entry, Layout, render};
use crate::signin::Requester;
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Certificate, Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

mod security;
pub use security::{passkey_message, password_message, second_factor_message};

/// Longest wait to open the connection. The library applies it to nothing else.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest a whole send or check takes, so a silent mail server cannot leave it waiting.
const SEND_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    limit: Duration,
}

/// A subject, the plain text body and the same message as HTML.
#[derive(Clone)]
pub struct Mail {
    pub subject: String,
    pub body: String,
    pub html: String,
}

impl Mailer {
    pub fn new(cfg: &SmtpConfig) -> anyhow::Result<Mailer> {
        let tls = match cfg.tls {
            SmtpTls::None => Tls::None,
            mode => {
                let mut params = TlsParameters::builder(cfg.host.clone());
                if let Some(path) = &cfg.ca_file {
                    let pem = std::fs::read(path)
                        .map_err(|e| anyhow::anyhow!("SMTP_CA_FILE {}: {e}", path.display()))?;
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
        Ok(Mailer {
            transport: builder.build(),
            from: cfg.from.parse()?,
            limit: SEND_LIMIT,
        })
    }

    /// The same mailer giving up after `limit` instead of `SEND_LIMIT`.
    pub fn with_limit(mut self, limit: Duration) -> Mailer {
        self.limit = limit;
        self
    }

    /// Connect, negotiate TLS and sign in without sending anything.
    pub async fn check(&self) -> anyhow::Result<()> {
        if !self.within(self.transport.test_connection()).await?? {
            anyhow::bail!("the mail server did not accept the connection");
        }
        Ok(())
    }

    pub async fn send(&self, to: &str, mail: Mail) -> anyhow::Result<()> {
        self.send_replying(to, mail, None).await
    }

    /// `send`, with answers going to `reply_to` (issues from email, `inbound`).
    pub async fn send_replying(
        &self,
        to: &str,
        mail: Mail,
        reply_to: Option<&str>,
    ) -> anyhow::Result<()> {
        let mut builder = Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(None, to.parse()?));
        if let Some(address) = reply_to {
            builder = builder.reply_to(Mailbox::new(None, address.parse()?));
        }
        let message = builder
            .subject(mail.subject)
            .multipart(MultiPart::alternative_plain_html(mail.body, mail.html))?;
        self.within(self.transport.send(message))
            .await?
            .map_err(SendError::from)?;
        Ok(())
    }

    /// The server may have taken the mail and only failed to say so: the error does not
    /// claim that nothing went out.
    async fn within<T>(&self, step: impl Future<Output = T>) -> anyhow::Result<T> {
        tokio::time::timeout(self.limit, step).await.map_err(|_| {
            anyhow::anyhow!(
                "the mail server did not answer within {} s; the mail may or may not have left",
                self.limit.as_secs()
            )
        })
    }
}

/// The desktop app's link for an invitation code (Settings, Members offers it for copying; the
/// app takes it with `Open link from clipboard`).
pub fn invite_link(token: &str) -> String {
    format!("tracklet://invite/{token}")
}

/// How a sign-in mail speaks to the app that asked for it.
struct Wording {
    /// The sentence over the code.
    intro: &'static str,
    button: &'static str,
    /// What the plain text says before the link.
    open: &'static str,
    asked: &'static str,
}

fn wording_for(requester: Requester, lang: Lang) -> Wording {
    use i18n::*;
    let [intro, button, open, asked] = match requester {
        Requester::Ios => [
            MAIL_SIGN_IN_IOS_INTRO,
            MAIL_SIGN_IN_PHONE_BUTTON,
            MAIL_SIGN_IN_PHONE_OPEN,
            MAIL_SIGN_IN_IOS_ASKED,
        ],
        Requester::Android => [
            MAIL_SIGN_IN_ANDROID_INTRO,
            MAIL_SIGN_IN_PHONE_BUTTON,
            MAIL_SIGN_IN_PHONE_OPEN,
            MAIL_SIGN_IN_ANDROID_ASKED,
        ],
        Requester::Web => [
            MAIL_SIGN_IN_WEB_INTRO,
            MAIL_SIGN_IN_WEB_BUTTON,
            MAIL_SIGN_IN_WEB_OPEN,
            MAIL_SIGN_IN_WEB_ASKED,
        ],
        Requester::Desktop => [
            MAIL_SIGN_IN_DESKTOP_INTRO,
            MAIL_SIGN_IN_DESKTOP_BUTTON,
            MAIL_SIGN_IN_DESKTOP_OPEN,
            MAIL_SIGN_IN_DESKTOP_ASKED,
        ],
    }
    .map(|message| lang.t(message));
    Wording {
        intro,
        button,
        open,
        asked,
    }
}

/// Where the mail's button leads. The secrets sit in the fragment, which browsers do not send to
/// the server, so they reach no access log. A phone's link opens its app (`app_links`), which
/// fills in the code; without the app it shows the same page as in a browser.
fn sign_in_link(public_url: &str, code: &str, token: &str, requester: Requester) -> String {
    match requester {
        Requester::Ios | Requester::Android => {
            format!(
                "{public_url}{}#{token}&code={code}",
                crate::app_links::SIGN_IN_PATH
            )
        }
        Requester::Web => format!("{public_url}/auth/open?from=web#{token}"),
        Requester::Desktop => format!("{public_url}/auth/open#{token}"),
    }
}

/// The sign-in mail. `public_url` hosts the page behind the link: mail clients refuse to make
/// `tracklet://` addresses clickable.
pub fn sign_in_message(
    public_url: &str,
    code: &str,
    token: &str,
    minutes: i64,
    requester: Requester,
    lang: Lang,
) -> Mail {
    let words = wording_for(requester, lang);
    let link = sign_in_link(public_url, code, token, requester);
    let minutes = minutes.to_string();
    let values = [("code", code), ("minutes", minutes.as_str())];
    let say = |message| fill(lang.t(message), &values);
    // Mail apps offer a code to the keyboard when the words around it say what it is, and show
    // the subject in the notification.
    let subject = match requester {
        Requester::Desktop => say(i18n::MAIL_SIGN_IN_SUBJECT),
        _ => say(i18n::MAIL_SIGN_IN_SUBJECT_WITH_CODE),
    };
    Mail {
        subject,
        body: format!(
            "{lead}\n\n    {code}\n\n{intro}\n\n{open}\n\n{link}\n\n{expiry}\n\n{asked}\n{server}\n",
            lead = say(i18n::MAIL_SIGN_IN_TEXT_LEAD),
            intro = words.intro,
            open = words.open,
            expiry = say(i18n::MAIL_SIGN_IN_TEXT_EXPIRY),
            asked = words.asked,
            server = server_line(public_url, lang),
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &say(i18n::MAIL_SIGN_IN_PREVIEW),
            title: lang.t(i18n::MAIL_SIGN_IN_TITLE),
            intro: words.intro,
            code: Some(code),
            button: Some((words.button, &link)),
            note: &say(i18n::MAIL_SIGN_IN_NOTE),
            footer: &format!("{} {}", words.asked, sent_by(public_url, lang)),
            ..frame(lang)
        }),
    }
}

/// The code that confirms deleting the account it is mailed to. No link: opening the mail, or a
/// scanner following what is in it, does nothing.
pub fn erase_message(public_url: &str, code: &str, minutes: i64, lang: Lang) -> Mail {
    let minutes = minutes.to_string();
    let values = [("code", code), ("minutes", minutes.as_str())];
    let say = |message| fill(lang.t(message), &values);
    let intro = lang.t(i18n::MAIL_ERASE_INTRO);
    let note = say(i18n::MAIL_ERASE_NOTE);
    Mail {
        subject: say(i18n::MAIL_ERASE_SUBJECT),
        body: format!(
            "{lead}\n\n    {code}\n\n{intro}\n\n{note}\n\n{server}\n",
            lead = lang.t(i18n::MAIL_ERASE_TEXT_LEAD),
            server = server_line(public_url, lang),
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &say(i18n::MAIL_ERASE_PREVIEW),
            title: lang.t(i18n::MAIL_ERASE_TITLE),
            intro,
            code: Some(code),
            note: &note,
            footer: &sent_by(public_url, lang),
            ..frame(lang)
        }),
    }
}

/// An invitation, naming who invites and to what, in the inviter's language.
pub fn invitation_message(
    public_url: &str,
    email: &str,
    token: &str,
    inviter: &str,
    workspace: &str,
    lang: Lang,
) -> Mail {
    let link = format!("{public_url}/invite#{token}");
    let values = [
        ("email", email),
        ("inviter", inviter),
        ("workspace", workspace),
        ("url", public_url),
    ];
    let say = |message| fill(lang.t(message), &values);
    let intro = say(i18n::MAIL_INVITE_INTRO);
    let paste = lang.t(i18n::MAIL_INVITE_PASTE);
    let expires = lang.t(i18n::MAIL_INVITE_EXPIRES);
    Mail {
        // One line, whatever the names hold.
        subject: say(i18n::MAIL_INVITE_SUBJECT).replace(['\r', '\n'], " "),
        body: format!(
            "{lead}\n\n{open}\n\n{link}\n\n{sign_in}\n\n{paste}\n\n    {token}\n\n{expires}\n",
            lead = say(i18n::MAIL_INVITE_TEXT_LEAD),
            open = lang.t(i18n::MAIL_INVITE_TEXT_OPEN),
            sign_in = say(i18n::MAIL_INVITE_TEXT_SIGN_IN),
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &intro,
            title: &say(i18n::MAIL_INVITE_TITLE),
            intro: &intro,
            button: Some((lang.t(i18n::MAIL_INVITE_BUTTON), &link)),
            paste: Some((paste, token)),
            note: expires,
            footer: &sent_by(public_url, lang),
            ..frame(lang)
        }),
    }
}

/// What happened since the last mail: `entries`, then how many more were left out.
pub fn notification_message(public_url: &str, entries: &[Entry], more: usize) -> Mail {
    let subject = match (entries, more) {
        ([one], 0) => format!("{}: {}", one.title, one.detail),
        _ => format!("{} updates on Tracklet", entries.len() + more),
    };
    let left_out = match more {
        0 => String::new(),
        n => format!("And {n} more in your inbox."),
    };
    let note = format!(
        "{left_out}{}Change what is mailed in Settings, Notifications.",
        if left_out.is_empty() { "" } else { " " }
    );
    let lines: String = entries
        .iter()
        .map(|e| format!("{}\n{}\n{}\n\n", e.title, e.detail, e.url))
        .collect();
    Mail {
        // One line, whatever the titles hold.
        subject: subject.replace(['\r', '\n'], " "),
        body: format!("{lines}{note}\n"),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &subject,
            title: "Your Tracklet inbox",
            entries,
            note: &note,
            footer: &sent_by(public_url, Lang::default()),
            ..frame(Lang::default())
        }),
    }
}

/// What the operator of the server is told when something stopped working.
pub fn operator_message(public_url: &str, problem: &str) -> Mail {
    let body = format!(
        "{problem} See `ctl.sh status` and `ctl.sh logs` on the server at {public_url}. This is \
         not mailed again for a day."
    );
    Mail {
        subject: "Tracklet server needs attention".into(),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: problem,
            title: "Tracklet server needs attention",
            intro: &body,
            footer: &sent_by(public_url, Lang::default()),
            ..frame(Lang::default())
        }),
        body: format!("{body}\n"),
    }
}

/// A report of what someone wrote (`reports`), for whoever runs the server. `facts` is one fact a
/// line; `note` and `text` are what people typed.
pub fn report_message(public_url: &str, facts: &str, note: &str, text: &str) -> Mail {
    let note = if note.is_empty() { "(none)" } else { note };
    let entries: Vec<Entry> = facts
        .lines()
        .map(|line| (line, ""))
        .chain([("Their note", note), ("Reported text", text)])
        .map(|(title, detail)| Entry {
            title: title.to_string(),
            detail: detail.to_string(),
            url: public_url.to_string(),
        })
        .collect();
    Mail {
        subject: "Tracklet: content was reported".into(),
        body: format!("{facts}\n\nTheir note:\n{note}\n\nReported text:\n{text}\n"),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: "Content was reported",
            title: "Content was reported",
            entries: &entries,
            footer: &sent_by(public_url, Lang::default()),
            ..Layout::default()
        }),
    }
}

pub fn test_message(public_url: &str) -> Mail {
    let body = format!("Mail delivery of the Tracklet server at {public_url} works.");
    Mail {
        subject: "Tracklet test email".into(),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &body,
            title: "Email works",
            intro: &body,
            footer: &sent_by(public_url, Lang::default()),
            ..frame(Lang::default())
        }),
        body: format!("{body}\n"),
    }
}

fn icon_address(public_url: &str) -> String {
    format!("{public_url}{}", crate::signin_page::ICON_PATH)
}

fn sent_by(public_url: &str, lang: Lang) -> String {
    fill(lang.t(i18n::MAIL_SENT_BY), &[("url", public_url)])
}

fn server_line(public_url: &str, lang: Lang) -> String {
    fill(lang.t(i18n::MAIL_SERVER), &[("url", public_url)])
}

/// What every page in `lang` holds.
fn frame(lang: Lang) -> Layout<'static> {
    Layout {
        lang: lang.code(),
        fallback: lang.t(i18n::MAIL_BUTTON_FALLBACK),
        ..Layout::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mails_say_the_same_in_text_and_html_and_escape_values() {
        let mail = sign_in_message(
            "https://t.example",
            "ABCD-EFGH",
            "ml_secret",
            15,
            Requester::Desktop,
            Lang::default(),
        );
        for part in [&mail.body, &mail.html] {
            assert!(part.contains("ABCD-EFGH"));
            assert!(part.contains("https://t.example/auth/open#ml_secret"));
            assert!(!part.contains("tracklet://"), "mail clients cannot open it");
        }
        assert_eq!(mail.subject, "Your Tracklet sign-in code");
        let invite = invitation_message(
            "https://t.example",
            "\"<b>\"@x.test",
            "inv_code",
            "Ada\r\n<i>",
            "Demo",
            Lang::default(),
        );
        assert!(invite.html.contains("&quot;&lt;b&gt;&quot;@x.test"));
        assert!(!invite.html.contains("<b>") && !invite.html.contains("<i>"));
        assert!(!invite.subject.contains(['\r', '\n']));
        assert!(mail.html.contains("https://t.example/brand/icon.png"));
        // `MAIL_PREVIEW=<dir> cargo test -p server mails_say` writes the pages to look at.
        if let Ok(dir) = std::env::var("MAIL_PREVIEW") {
            preview(std::path::Path::new(&dir));
        }
    }

    #[test]
    fn each_app_gets_its_own_words_and_link() {
        let at = |requester| {
            let english = Lang::default();
            sign_in_message(
                "https://t.example",
                "481927",
                "ml_s",
                15,
                requester,
                english,
            )
        };
        for (requester, link, words) in [
            (
                Requester::Ios,
                "https://t.example/auth/app#ml_s&code=481927",
                "iPhone",
            ),
            (
                Requester::Android,
                "https://t.example/auth/app#ml_s&code=481927",
                "Android",
            ),
            (
                Requester::Web,
                "https://t.example/auth/open?from=web#ml_s",
                "browser",
            ),
        ] {
            let mail = at(requester);
            assert!(mail.body.contains(link), "{}", mail.body);
            assert!(
                mail.html.contains(&link.replace('&', "&amp;")),
                "{requester:?}"
            );
            assert!(mail.body.contains(words) && mail.html.contains(words));
            // What a mail app needs to offer the code to the keyboard.
            assert_eq!(mail.subject, "481927 is your Tracklet sign-in code");
            assert!(
                mail.body
                    .starts_with("Your Tracklet sign-in code is:\n\n    481927")
            );
        }
    }

    #[test]
    fn a_french_reader_gets_french_and_names_stay_as_they_are() {
        let french = Lang::pick("fr-FR");
        let url = "https://t.example";
        let code = sign_in_message(url, "481927", "ml_s", 15, Requester::Web, french);
        assert_eq!(code.subject, "481927 est votre code de connexion Tracklet");
        let erase = erase_message(url, "481927", 15, french);
        let invite = invitation_message(url, "a@x.test", "inv_c", "{email}", "{url}", french);
        assert!(
            invite
                .body
                .starts_with("{email} vous invite dans l’espace de travail {url}")
        );
        for mail in [&code, &erase, &invite] {
            assert!(mail.html.contains("<html lang=\"fr\">"));
            for english in ["Your ", "expire in", "Sent by", "Button not working"] {
                assert!(!mail.body.contains(english), "{}", mail.body);
                assert!(!mail.html.contains(english), "{english}");
            }
        }
        assert!(code.body.contains("dans 15 minutes") && !code.body.contains('{'));
    }

    /// Every mail as a page, to look at in a browser.
    fn preview(dir: &std::path::Path) {
        let url = "https://tracklet.example.com";
        let write = |name: &str, mail: Mail| std::fs::write(dir.join(name), mail.html).unwrap();
        write(
            "sign-in-iphone.html",
            sign_in_message(
                url,
                "481927",
                "ml_Qm9yZ2Vz",
                15,
                Requester::Ios,
                Lang::default(),
            ),
        );
        write(
            "sign-in-desktop.html",
            sign_in_message(
                url,
                "KY7N-252H",
                "ml_Qm9yZ2Vz",
                15,
                Requester::Desktop,
                Lang::default(),
            ),
        );
        write(
            "invitation.html",
            invitation_message(
                url,
                "sam@example.com",
                "inv_Qm9yZ2Vz",
                "Ada Moreau",
                "Analytical",
                Lang::default(),
            ),
        );
        let entry = |title: &str, detail: &str| Entry {
            title: title.into(),
            detail: detail.into(),
            url: format!("{url}/open#ENG-12"),
        };
        write(
            "notifications.html",
            notification_message(
                url,
                &[
                    entry("ENG-12 Sign in from the mail", "Ada mentioned you"),
                    entry("DES-4 App icon", "Grace assigned you"),
                ],
                3,
            ),
        );
    }
}
