//! What an inbound mail says, read from its raw bytes: who sent it, whether the receiving mail
//! server vouched for that, whether a program sent it, and its text without quoted history.
//!
//! The `From:` header alone proves nothing: anyone can write any address there. A mail counts as
//! from its sender only when the topmost `Authentication-Results` header, the one the receiving
//! server adds, carries the server's own name (`INBOUND_MAIL_AUTHSERV`) and says DMARC passed
//! naming the `From:` domain, or DKIM passed for it. A mail with more than one `From:` is refused.
//! Owns: `Inbound`, `read`, `authenticated`, `automatic`, `trim_reply`, `clip`. Not allowed: IO.
use mail_parser::{Message, MessageParser};

/// Longest description or comment kept, in bytes.
pub const MAX_TEXT: usize = 50_000;

/// One inbound mail, as far as Tracklet uses it.
#[derive(Debug)]
pub struct Inbound {
    /// The `From:` address, lowercase.
    pub from: String,
    pub subject: String,
    /// The text body (the HTML one as text when there is none).
    pub text: String,
    pub message_id: Option<String>,
    pub attachments: usize,
    /// Sent by a program (an auto-reply, a list, a bounce): never acted on.
    pub automatic: bool,
    /// The receiving server vouched for `from` (see the module's header).
    pub authenticated: bool,
}

/// Read `raw`; `None` when it has no single sender address.
pub fn read(raw: &[u8], authserv: &str) -> Option<Inbound> {
    let message = MessageParser::new().parse(raw)?;
    // Exactly one `From:` header (RFC 5322): with two, the one a verifier checked may not be the
    // one read here.
    if message.headers().all("From").count() != 1 {
        return None;
    }
    let from = message.from()?;
    if from.iter().count() != 1 || from.mailboxes().count() != 1 {
        return None;
    }
    let from = from.first()?.address()?.trim().to_ascii_lowercase();
    let domain = from.rsplit_once('@')?.1.to_string();
    if domain.is_empty() || from.starts_with('@') {
        return None;
    }
    let results: Vec<String> = message
        .headers()
        .all("Authentication-Results")
        .map(|h| String::from_utf8_lossy(h.raw_value()).into_owned())
        .collect();
    Some(Inbound {
        authenticated: authenticated(results.first().map(String::as_str), authserv, &domain),
        automatic: automatic(&message, &from),
        subject: message.subject().unwrap_or_default().trim().to_string(),
        text: message
            .body_text(0)
            .map(|t| t.into_owned())
            .unwrap_or_default(),
        message_id: message.message_id().map(str::to_string),
        attachments: message.attachments().len(),
        from,
    })
}

/// Whether the topmost `Authentication-Results` value (`results`) is the receiving server's
/// (`authserv`) and vouches for `from_domain`: DMARC passed and names it (`header.from`), or DKIM
/// passed for it or for a domain it belongs to.
pub fn authenticated(results: Option<&str>, authserv: &str, from_domain: &str) -> bool {
    let Some(results) = results else {
        return false;
    };
    let text = without_comments(results).to_ascii_lowercase();
    let mut parts = text.split(';').map(str::trim);
    // The server's name, optionally followed by a version number.
    let server = parts
        .next()
        .unwrap_or("")
        .split_whitespace()
        .next()
        .unwrap_or("");
    if authserv.is_empty() || server != authserv.to_ascii_lowercase() {
        return false;
    }
    let from_domain = from_domain.to_ascii_lowercase();
    let aligned = |d: &str| {
        let d = d.trim_start_matches('@').trim_matches('"');
        !d.is_empty() && (from_domain == d || from_domain.ends_with(&format!(".{d}")))
    };
    parts.any(|result| {
        let mut words = result.split_whitespace();
        let Some(verdict) = words.next() else {
            return false;
        };
        let props: Vec<(&str, &str)> = words.filter_map(|w| w.split_once('=')).collect();
        let prop = |name: &str| props.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
        match verdict {
            "dmarc=pass" => prop("header.from").is_some_and(aligned),
            "dkim=pass" => prop("header.d")
                .or_else(|| prop("header.i").and_then(|i| i.rsplit_once('@').map(|(_, d)| d)))
                .is_some_and(aligned),
            _ => false,
        }
    })
}

/// `text` without `(comments)`, which may hold anything.
fn without_comments(text: &str) -> String {
    let mut depth = 0usize;
    text.chars()
        .filter(|c| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect()
}

/// Whether a program sent `message`: an auto-reply, a bounce, a mailing list or bulk mail.
fn automatic(message: &Message<'_>, from: &str) -> bool {
    let headers = message.headers();
    let text = |name: &str| {
        headers.get(name).map(|h| {
            String::from_utf8_lossy(h.raw_value())
                .trim()
                .to_ascii_lowercase()
        })
    };
    let local = from.split('@').next().unwrap_or("");
    text("Auto-Submitted").is_some_and(|v| v != "no")
        || text("Precedence").is_some_and(|v| matches!(v.as_str(), "bulk" | "list" | "junk"))
        || headers.contains("List-Id")
        || headers.contains("X-Autoreply")
        || headers.contains("X-Autorespond")
        || matches!(local, "mailer-daemon" | "postmaster")
}

/// A reply's own words: the quoted mail it answers and the signature are cut.
pub fn trim_reply(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let header_block = || {
            lines[i + 1..]
                .iter()
                .take(4)
                .any(|l| l.trim_start().starts_with("Sent:") || l.trim_start().starts_with("Date:"))
        };
        if *line == "-- "
            || t.starts_with("-----Original Message-----")
            || (t.ends_with("wrote:") && (t.starts_with("On ") || t.starts_with("Le ")))
            || (t.starts_with("From:") && header_block())
            || t.starts_with('>')
        {
            end = i;
            break;
        }
    }
    let kept = lines[..end].join("\n");
    kept.trim().to_string()
}

/// `text` cut to `max` bytes at a character boundary.
pub fn clip(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut at = max;
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    &text[..at]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER: &str = "mx.inbound.test";

    fn ok(results: &str, from: &str) -> bool {
        authenticated(Some(results), SERVER, from)
    }

    #[test]
    fn authenticated_trusts_only_the_receiving_servers_verdict() {
        assert!(ok(
            "mx.inbound.test; dmarc=pass header.from=acme.test",
            "acme.test"
        ));
        assert!(ok(
            "mx.inbound.test 1; spf=fail; dmarc=pass (p=reject) header.from=acme.test",
            "acme.test"
        ));
        assert!(ok(
            "MX.Inbound.Test; DKIM=pass header.d=acme.test header.s=s1",
            "acme.test"
        ));
        assert!(ok(
            "mx.inbound.test; dkim=pass header.d=acme.test",
            "mail.acme.test"
        ));
        assert!(ok(
            "mx.inbound.test; dkim=pass header.i=@acme.test",
            "acme.test"
        ));
        // Another server's name, a failing verdict, or a signature of another domain.
        assert!(!ok(
            "evil.test; dmarc=pass header.from=acme.test",
            "acme.test"
        ));
        assert!(!ok(
            "mx.inbound.test; dmarc=fail header.from=acme.test",
            "acme.test"
        ));
        assert!(!ok(
            "mx.inbound.test; spf=pass smtp.mailfrom=acme.test",
            "acme.test"
        ));
        assert!(!ok(
            "mx.inbound.test; dkim=pass header.d=evil.test",
            "acme.test"
        ));
        assert!(!ok(
            "mx.inbound.test; dkim=pass header.d=acme.test",
            "notacme.test"
        ));
        assert!(!ok(
            "mx.inbound.test; dmarc=pass header.from=evil.test",
            "acme.test"
        ));
        // A DMARC pass that does not name the `From:` domain proves nothing about it.
        assert!(!ok("mx.inbound.test; dmarc=pass", "acme.test"));
        assert!(!ok(
            "mx.inbound.test; dmarc=pass (p=none) policy.dmarc=none",
            "acme.test"
        ));
        // A verdict hidden in a comment does not count.
        assert!(!ok(
            "mx.inbound.test; dmarc=fail (dmarc=pass header.from=acme.test)",
            "acme.test"
        ));
        assert!(!ok(
            "mx.inbound.test (mx.inbound.test; dmarc=pass); none",
            "acme.test"
        ));
        assert!(!authenticated(None, SERVER, "acme.test"));
        assert!(!authenticated(Some("; dmarc=pass"), "", "acme.test"));
    }

    fn mail(headers: &str, body: &str) -> Vec<u8> {
        format!("{headers}\r\nSubject: Hello\r\nMessage-ID: <m1@acme.test>\r\n\r\n{body}\r\n")
            .into_bytes()
    }

    #[test]
    fn read_uses_only_the_topmost_authentication_results() {
        let genuine = "Authentication-Results: mx.inbound.test; dmarc=pass header.from=acme.test";
        let forged = "Authentication-Results: mx.inbound.test; dmarc=pass header.from=acme.test";
        let raw = mail(&format!("{genuine}\r\nFrom: Ada <Ada@Acme.Test>"), "Hi");
        let m = read(&raw, SERVER).unwrap();
        assert!(m.authenticated);
        assert_eq!(m.from, "ada@acme.test");
        assert_eq!(m.subject, "Hello");
        assert_eq!(m.message_id.as_deref(), Some("m1@acme.test"));
        // The sender's own header below the receiving server's failing one changes nothing.
        let raw = mail(
            &format!(
                "Authentication-Results: mx.inbound.test; dmarc=fail header.from=acme.test\r\n{forged}\r\nFrom: ada@acme.test"
            ),
            "Hi",
        );
        assert!(!read(&raw, SERVER).unwrap().authenticated);
        let raw = mail("From: ada@acme.test", "Hi");
        assert!(!read(&raw, SERVER).unwrap().authenticated);
    }

    #[test]
    fn read_refuses_a_mail_without_one_sender() {
        assert!(read(&mail("To: x@y.test", "Hi"), SERVER).is_none());
        assert!(read(&mail("From: a@acme.test, b@acme.test", "Hi"), SERVER).is_none());
        assert!(read(&mail("From: nobody", "Hi"), SERVER).is_none());
        // Two `From:` headers: refused, whichever one the verdict was about.
        let vouched = "Authentication-Results: mx.inbound.test; dmarc=pass header.from=evil.test";
        let raw = mail(
            &format!("{vouched}\r\nFrom: eve@evil.test\r\nFrom: ada@acme.test"),
            "Hi",
        );
        assert!(read(&raw, SERVER).is_none());
        let raw = mail("From: ada@acme.test\r\nFrom: ada@acme.test", "Hi");
        assert!(read(&raw, SERVER).is_none());
    }

    #[test]
    fn read_knows_mail_sent_by_programs() {
        for h in [
            "Auto-Submitted: auto-replied",
            "Precedence: bulk",
            "List-Id: <team.lists.acme.test>",
            "X-Autoreply: yes",
        ] {
            let raw = mail(&format!("From: ada@acme.test\r\n{h}"), "Away");
            assert!(read(&raw, SERVER).unwrap().automatic, "{h}");
        }
        assert!(
            read(&mail("From: MAILER-DAEMON@acme.test", "Bounce"), SERVER)
                .unwrap()
                .automatic
        );
        let raw = mail("From: ada@acme.test\r\nAuto-Submitted: no", "Hi");
        assert!(!read(&raw, SERVER).unwrap().automatic);
    }

    #[test]
    fn read_takes_the_html_body_as_text_when_there_is_no_text() {
        let raw = b"From: ada@acme.test\r\nSubject: Hi\r\nContent-Type: text/html\r\n\r\n<p>Bold <b>move</b></p>\r\n";
        let m = read(raw, SERVER).unwrap();
        assert!(
            m.text.contains("Bold") && m.text.contains("move") && !m.text.contains("<b>"),
            "{}",
            m.text
        );
    }

    #[test]
    fn trim_reply_keeps_only_the_new_words() {
        let reply = "Looks good, ship it.\n\nOn Mon, 5 Dec 2026 at 10:00, Tracklet <no-reply@t.test> wrote:\n> ENG-12 Fix\n> Ada commented";
        assert_eq!(trim_reply(reply), "Looks good, ship it.");
        assert_eq!(trim_reply("Yes\n-- \nAda\nCEO"), "Yes");
        assert_eq!(
            trim_reply("Yes\n\n-----Original Message-----\nFrom: x"),
            "Yes"
        );
        assert_eq!(
            trim_reply("Yes\n\nFrom: Tracklet\nSent: Monday\nTo: Ada"),
            "Yes"
        );
        assert_eq!(trim_reply("> quoted only"), "");
        assert_eq!(trim_reply("Line one\nLine two"), "Line one\nLine two");
    }

    #[test]
    fn clip_cuts_at_a_character_boundary() {
        assert_eq!(clip("héllo", 2), "h");
        assert_eq!(clip("héllo", 3), "hé");
        assert_eq!(clip("abc", 10), "abc");
    }
}
