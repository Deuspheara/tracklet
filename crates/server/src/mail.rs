//! Outgoing mail over SMTP: STARTTLS or implicit TLS, optional credentials, and the messages the
//! server sends (sign-in code, account deletion code, invitation, test message), each as plain text and HTML
//! (`mail_html`).
//!
//! Owns: `Mailer` and the wording of every mail. Entry points: `Mailer::new` (startup),
//! `Mailer::send`. Not allowed: database access.
use crate::config::{SmtpConfig, SmtpTls};
use crate::mail_html::{Entry, Layout, render};
use crate::signin::Requester;
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Certificate, Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

/// Longest wait for the mail server on one connection step.
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

/// A subject, the plain text body and the same message as HTML.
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
            .timeout(Some(TIMEOUT));
        if let (Some(user), Some(password)) = (&cfg.username, &cfg.password) {
            builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
        }
        Ok(Mailer {
            transport: builder.build(),
            from: cfg.from.parse()?,
        })
    }

    /// Connect, negotiate TLS and sign in without sending anything.
    pub async fn check(&self) -> anyhow::Result<()> {
        if !self.transport.test_connection().await? {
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
        self.transport.send(message).await?;
        Ok(())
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
    asked_from: &'static str,
}

fn wording_for(requester: Requester) -> Wording {
    match requester {
        Requester::Ios => Wording {
            intro: "Enter this code in Tracklet on your iPhone or iPad.",
            button: "Open Tracklet",
            open: "Or open this link on that device:",
            asked_from: "the Tracklet app for iPhone and iPad",
        },
        Requester::Android => Wording {
            intro: "Enter this code in Tracklet on your Android device.",
            button: "Open Tracklet",
            open: "Or open this link on that device:",
            asked_from: "the Tracklet app for Android",
        },
        Requester::Web => Wording {
            intro: "Enter this code in the browser tab where you asked to sign in.",
            button: "Sign in on the web",
            open: "Or open this link in that browser:",
            asked_from: "Tracklet in a web browser",
        },
        Requester::Desktop => Wording {
            intro: "Enter this code in the Tracklet desktop app.",
            button: "Sign in",
            open: "Or open this link on that computer:",
            asked_from: "the Tracklet desktop app",
        },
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
) -> Mail {
    let words = wording_for(requester);
    let link = sign_in_link(public_url, code, token, requester);
    let expiry = format!(
        "The code and the button work once and expire in {minutes} minutes. If you did not ask \
         to sign in, ignore this email: nobody gets in without it."
    );
    // Mail apps offer a code to the keyboard when the words around it say what it is, and show
    // the subject in the notification.
    let subject = match requester {
        Requester::Desktop => "Your Tracklet sign-in code".to_string(),
        _ => format!("{code} is your Tracklet sign-in code"),
    };
    let asked = format!("Asked from {}.", words.asked_from);
    Mail {
        subject,
        body: format!(
            "Your Tracklet sign-in code is:\n\n    {code}\n\n\
             {intro}\n\n\
             {open}\n\n{link}\n\n\
             The code and the link work once and expire in {minutes} minutes.\n\
             If you did not ask to sign in, ignore this email.\n\n\
             {asked}\nServer: {public_url}\n",
            intro = words.intro,
            open = words.open,
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &format!("Your sign-in code is {code}"),
            title: "Your sign-in code",
            intro: words.intro,
            code: Some(code),
            button: Some((words.button, &link)),
            note: &expiry,
            footer: &format!("{asked} {}", sent_by(public_url)),
            ..Layout::default()
        }),
    }
}

/// The code that confirms deleting the account it is mailed to. No link: opening the mail, or a
/// scanner following what is in it, does nothing.
pub fn erase_message(public_url: &str, code: &str, minutes: i64) -> Mail {
    let intro = "Someone signed in as you asked to delete your Tracklet account. Type this code \
                 in the app to confirm. Deleting cannot be undone.";
    let note = format!(
        "The code works once and expires in {minutes} minutes. If you did not ask for this, \
         ignore this email and sign out of the devices you do not know in Settings."
    );
    Mail {
        subject: format!("{code} confirms deleting your Tracklet account"),
        body: format!(
            "Your code to delete your Tracklet account is:\n\n    {code}\n\n{intro}\n\n{note}\n\n\
             Server: {public_url}\n"
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &format!("Your code to delete your account is {code}"),
            title: "Delete your account",
            intro,
            code: Some(code),
            note: &note,
            footer: &sent_by(public_url),
            ..Layout::default()
        }),
    }
}

/// An invitation, naming who invites and to what.
pub fn invitation_message(
    public_url: &str,
    email: &str,
    token: &str,
    inviter: &str,
    workspace: &str,
) -> Mail {
    let link = format!("{public_url}/invite#{token}");
    let title = format!("Join {workspace} on Tracklet");
    let intro = format!(
        "{inviter} invited you to the {workspace} workspace. Open the invitation, sign in as \
         {email}, then accept."
    );
    Mail {
        // One line, whatever the names hold.
        subject: format!("{inviter} invited you to {workspace} on Tracklet")
            .replace(['\r', '\n'], " "),
        body: format!(
            "{inviter} invited you to the {workspace} workspace on Tracklet.\n\n\
             1. Open this link:\n\n{link}\n\n\
             2. Sign in as {email} (a desktop app connects to {public_url}), then accept.\n\n\
             Or paste this code in the desktop app:\n\n    {token}\n\n\
             The invitation expires in 7 days.\n"
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &intro,
            title: &title,
            intro: &intro,
            button: Some(("Accept invitation", &link)),
            paste: Some(("Or paste this code in the desktop app:", token)),
            note: "The invitation expires in 7 days.",
            footer: &sent_by(public_url),
            ..Layout::default()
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
            footer: &sent_by(public_url),
            ..Layout::default()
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
            footer: &sent_by(public_url),
            ..Layout::default()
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
            footer: &sent_by(public_url),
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
            footer: &sent_by(public_url),
            ..Layout::default()
        }),
        body: format!("{body}\n"),
    }
}

fn icon_address(public_url: &str) -> String {
    format!("{public_url}{}", crate::signin_page::ICON_PATH)
}

fn sent_by(public_url: &str) -> String {
    format!("Sent by the Tracklet server at {public_url}")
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
        let at = |requester| sign_in_message("https://t.example", "481927", "ml_s", 15, requester);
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

    /// Every mail as a page, to look at in a browser.
    fn preview(dir: &std::path::Path) {
        let url = "https://tracklet.example.com";
        let write = |name: &str, mail: Mail| std::fs::write(dir.join(name), mail.html).unwrap();
        write(
            "sign-in-iphone.html",
            sign_in_message(url, "481927", "ml_Qm9yZ2Vz", 15, Requester::Ios),
        );
        write(
            "sign-in-desktop.html",
            sign_in_message(url, "KY7N-252H", "ml_Qm9yZ2Vz", 15, Requester::Desktop),
        );
        write(
            "invitation.html",
            invitation_message(
                url,
                "sam@example.com",
                "inv_Qm9yZ2Vz",
                "Ada Moreau",
                "Analytical",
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
