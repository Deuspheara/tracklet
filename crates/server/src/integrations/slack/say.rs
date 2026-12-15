//! What is written to Slack, and how Slack's text is read (ADR 0032, section 4): Tracklet's text
//! goes as `plain_text` (or escaped where mrkdwn is needed), so a title can neither mention
//! `@channel` nor make a link; Slack's markup comes back as plain text; Tracklet's addresses are
//! matched exactly.
//!
//! Owns: `clip`, `plain`, `escape`, `from_slack`, `issue_blocks`, `issue_address`, `Shown`, `quote_with_link`.
//! Not allowed: IO.
use serde_json::{Value, json};

/// Longest text of one block.
const MAX_TEXT: usize = 2_900;

/// What Slack takes in the description field of a form.
pub const DESCRIPTION_MAX: usize = 3000;

/// The quoted message and the link back to it, within what the description field takes: a long
/// quote is cut, never the link.
pub fn quote_with_link(quoted: &str, link: Option<&str>) -> String {
    let link = link.map_or_else(String::new, |l| format!("\nFrom Slack: {l}"));
    let room = DESCRIPTION_MAX.saturating_sub(link.chars().count());
    format!("{}{link}", clip(quoted, room))
}

/// Text cut to what one block holds, without control characters.
pub fn clip(text: &str, max: usize) -> String {
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
        .collect();
    if clean.chars().count() <= max {
        return clean;
    }
    let mut cut: String = clean.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// A `plain_text` object: Slack shows it as written.
pub fn plain(text: &str) -> Value {
    json!({ "type": "plain_text", "text": clip(text, MAX_TEXT), "emoji": false })
}

/// Text for a message's `text` field (what notifications show), which Slack reads as mrkdwn:
/// its three control characters escaped, so nothing in it mentions or links.
pub fn escape(text: &str) -> String {
    clip(text, MAX_TEXT)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Slack's message text as plain text: `<url|label>` becomes `label (url)`, `<url>` the url,
/// mentions their name or id, and the escapes undone.
pub fn from_slack(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let inner = &after[..end];
        let (target, label) = inner.split_once('|').unwrap_or((inner, ""));
        let shown = match target.chars().next() {
            Some('@' | '#' | '!') if !label.is_empty() => label.to_string(),
            Some('@' | '#' | '!') => target.to_string(),
            _ if label.is_empty() || label == target => target.to_string(),
            _ => format!("{label} ({target})"),
        };
        out.push_str(&shown);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    let unescaped = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    clip(&unescaped, max)
}

/// An issue as Slack shows it.
pub struct Shown {
    pub identifier: String,
    pub title: String,
    pub status: String,
    pub assignee: Option<String>,
    pub url: String,
}

/// A message, preview or answer about an issue: identifier and title, then its facts, then a
/// button that opens it. `lead`: what happened ("Ada created", "Moved to Done").
pub fn issue_blocks(issue: &Shown, lead: Option<&str>) -> Value {
    let mut facts = vec![issue.status.clone()];
    if let Some(a) = &issue.assignee {
        facts.push(a.clone());
    }
    let mut blocks = vec![];
    if let Some(lead) = lead {
        blocks.push(json!({ "type": "context", "elements": [plain(lead)] }));
    }
    blocks.push(json!({
        "type": "section",
        "text": plain(&format!("{} {}", issue.identifier, issue.title)),
    }));
    blocks.push(json!({ "type": "context", "elements": [plain(&facts.join(" · "))] }));
    blocks.push(json!({
        "type": "actions",
        "elements": [{
            "type": "button",
            "text": plain("Open in Tracklet"),
            "url": issue.url,
            "action_id": "open",
        }],
    }));
    Value::Array(blocks)
}

/// A whole message about an issue, with the text notifications show.
pub fn issue_message(issue: &Shown, lead: Option<&str>) -> Value {
    let fallback = match lead {
        Some(lead) => format!("{lead}: {} {}", issue.identifier, issue.title),
        None => format!("{} {}", issue.identifier, issue.title),
    };
    json!({ "text": escape(&fallback), "blocks": issue_blocks(issue, lead) })
}

/// The workspace slug and issue identifier of a Tracklet issue's address, when `url` is exactly
/// one of this server's (`public` is `PUBLIC_URL`).
pub fn issue_address(public: &str, url: &str) -> Option<(String, String)> {
    let base = url::Url::parse(public).ok()?;
    let u = url::Url::parse(url).ok()?;
    let same = u.scheme() == base.scheme()
        && u.host_str() == base.host_str()
        && u.port_or_known_default() == base.port_or_known_default()
        && u.username().is_empty()
        && u.password().is_none();
    if !same {
        return None;
    }
    let prefix = base.path().trim_end_matches('/');
    let path = u.path().strip_prefix(prefix)?;
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let [app, slug, issue, identifier, ..] = parts.as_slice() else {
        return None;
    };
    let word = |s: &str| {
        (1..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    (*app == "app" && *issue == "issue" && word(slug) && word(identifier))
        .then(|| (slug.to_string(), identifier.to_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracklet_text_cannot_mention_or_link() {
        assert_eq!(
            escape("<!channel> & <https://x|y>"),
            "&lt;!channel&gt; &amp; &lt;https://x|y&gt;"
        );
        assert_eq!(plain("<!here>")["type"], "plain_text");
        assert_eq!(clip("abcdef", 4), "abc…");
    }

    #[test]
    fn slack_markup_becomes_plain_text() {
        assert_eq!(
            from_slack(
                "see <https://e.test/a|the doc> &amp; <@U1> in <#C1|eng> <!here>",
                200
            ),
            "see the doc (https://e.test/a) & @U1 in eng !here"
        );
        assert_eq!(from_slack("<https://e.test>", 200), "https://e.test");
        assert_eq!(from_slack("a < b", 200), "a < b");
    }

    #[test]
    fn only_this_servers_issue_addresses_are_read() {
        let p = "https://tracklet.example.test";
        assert_eq!(
            issue_address(
                p,
                "https://tracklet.example.test/app/acme/issue/eng-12/fix-it"
            ),
            Some(("acme".into(), "ENG-12".into()))
        );
        for bad in [
            "http://tracklet.example.test/app/acme/issue/ENG-1",
            "https://tracklet.example.test:8443/app/acme/issue/ENG-1",
            "https://user@tracklet.example.test/app/acme/issue/ENG-1",
            "https://tracklet.example.test.evil.test/app/acme/issue/ENG-1",
            "https://tracklet.example.test/app/acme/issues/ENG-1",
            "https://tracklet.example.test/app/ac%2Fme/issue/ENG-1",
        ] {
            assert_eq!(issue_address(p, bad), None, "{bad}");
        }
    }

    #[test]
    fn a_long_quote_keeps_its_link() {
        let link = "https://acme.slack.com/archives/C1/p1700000000000100";
        let long = "> word\n".repeat(600);
        let cut = quote_with_link(&long, Some(link));
        assert!(cut.ends_with(&format!("From Slack: {link}")), "{cut}");
        assert!(cut.chars().count() <= DESCRIPTION_MAX);
        assert_eq!(quote_with_link("> hi\n", None), "> hi\n");
    }
}
