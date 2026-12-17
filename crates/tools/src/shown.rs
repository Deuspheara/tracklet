//! A reply of the agent as a chat shows it. A reply repeats text other people wrote, so it keeps
//! its links only while each leads to a known host; otherwise all of it is shown as written,
//! where nothing opens or loads.
//!
//! Owns: `inert`. Not allowed: IO, or changing what is stored.
use pulldown_cmark::{Event, Options, Parser, Tag};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

/// What a renderer may turn into a link without any markup: looser than what is checked before a
/// write, as `_www.…` and `1http://…` link too. The last group is a mail address's domain.
static BARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        // All that a browser would read as the authority, so nothing can hide after the host.
        r"(?i)(?:https?|ftp):[/\\]{2}([^\s/?#<]*)",
        r"|(www\.[^\s/?#<]+)",
        r"|[a-z0-9._+-]+@((?:[a-z0-9_-]+\.)+[a-z][a-z0-9_-]*)",
    ))
    .expect("a fixed pattern")
});

fn is_known(host: &str, known: &[String]) -> bool {
    known.iter().any(|k| host.eq_ignore_ascii_case(k))
}

/// Whether following `to` stays on this server or reaches a known host.
fn stays(to: &str, known: &[String]) -> bool {
    // A browser drops tabs and line breaks, and reads `\` as `/`.
    if to.contains(|c: char| c.is_control() || c.is_whitespace() || c == '\\') {
        return false;
    }
    let web = ["https://", "http://"].into_iter().find_map(|scheme| {
        let start = to.get(..scheme.len())?;
        start
            .eq_ignore_ascii_case(scheme)
            .then(|| &to[scheme.len()..])
    });
    match web {
        Some(rest) => is_known(
            rest.split(['/', '?', '#']).next().unwrap_or_default(),
            known,
        ),
        // A path of this server: no other scheme, and no other host.
        None => {
            !to.starts_with("//") && !to.split(['/', '?', '#']).next().unwrap_or("").contains(':')
        }
    }
}

fn names_unknown(text: &str, known: &[String]) -> bool {
    BARE.captures_iter(text).any(|c| {
        let Some(host) = c.get(1).or_else(|| c.get(2)).or_else(|| c.get(3)) else {
            return false;
        };
        let host = host.as_str().trim_end_matches([
            '.', ',', ';', ':', '!', ')', ']', '}', '"', '\'', '*', '_', '~', '>', '|', '`',
        ]);
        // `https://` in prose names no host.
        host.bytes().any(|b| b.is_ascii_alphanumeric()) && !is_known(host, known)
    })
}

/// Whether `text`, read as Markdown, could open or load something from an unknown host.
fn reaches_out(text: &str, known: &[String]) -> bool {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    // The words as they are read, entities and escapes undone; code is never a link.
    let mut words = String::new();
    let mut code = false;
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(Tag::Image { .. }) => return true,
            Event::Start(Tag::Link { dest_url, .. }) if !stays(&dest_url, known) => return true,
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::End(end) => {
                code = false;
                if !matches!(
                    end.to_owned(),
                    pulldown_cmark::TagEnd::Emphasis
                        | pulldown_cmark::TagEnd::Strong
                        | pulldown_cmark::TagEnd::Strikethrough
                        | pulldown_cmark::TagEnd::Link
                ) {
                    words.push('\n');
                }
            }
            Event::Text(t) if !code => words.push_str(&t),
            Event::SoftBreak | Event::HardBreak | Event::Code(_) => words.push('\n'),
            Event::Html(raw) | Event::InlineHtml(raw) => {
                let raw = raw.to_ascii_lowercase();
                if raw.contains("href") || raw.contains("src") {
                    return true;
                }
                words.push_str(&raw);
            }
            _ => {}
        }
    }
    names_unknown(&words, known)
}

/// `text` as it may be shown: unchanged, or as a code block when anything in it could lead to a
/// host that is not in `known` (hosts, with their port if any).
pub fn inert<'a>(text: &'a str, known: &[String]) -> Cow<'a, str> {
    if !reaches_out(text, known) {
        return Cow::Borrowed(text);
    }
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    Cow::Owned(format!("{fence}text\n{text}\n{fence}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        let known = ["github.com".to_string(), "docs.example".to_string()];
        inert(text, &known).into_owned()
    }

    #[test]
    fn a_reply_that_reaches_an_unknown_host_is_shown_as_written() {
        for text in [
            "[here](https://elsewhere.test/a)",
            "[here](//elsewhere.test)",
            "[here](/\\elsewhere.test)",
            "[here](&#104;ttps://elsewhere.test)",
            "[here][a]\n\n[a]: https://elsewhere.test",
            "<https://elsewhere.test>",
            "See https://elsewhere.test/?d=notes",
            "_www.elsewhere.test",
            "www&#46;elsewhere.test",
            "write to someone@elsewhere.test",
            "[run](javascript:alert)",
            "![x](https://github.com/a.png)",
            "<a href=\"x\">y</a>",
            "[https://elsewhere.test](https://github.com/a)",
            "https://github.com@elsewhere.test",
            "https://docs.example.elsewhere.test",
            "https://github.com\\a@elsewhere.test",
            "https://github.com\"@elsewhere.test",
            "https://github.com(.elsewhere.test",
            "www.github.com'.elsewhere.test",
        ] {
            let out = shown(text);
            assert!(out.starts_with("```text\n"), "{text}: {out}");
            assert!(out.contains(text), "{text}: {out}");
        }
    }

    #[test]
    fn an_ordinary_reply_is_left_alone() {
        for text in [
            "Done: **ENG-1** is closed.",
            "See [the change](https://github.com/acme/app/pull/1) and https://docs.example/a.",
            "[ENG-1](/acme/issue/ENG-1), [above](#top)",
            "Run `curl https://elsewhere.test` first.",
            "```sh\ncurl https://elsewhere.test\n```",
            "Use https:// for it. Bump react@18.2.0.",
            "(see https://github.com), \"https://docs.example\" and **https://github.com**.",
        ] {
            assert_eq!(shown(text), text);
        }
    }

    #[test]
    fn a_fence_in_the_reply_does_not_end_the_block() {
        let text = "````\na\n````\n\n[b](https://elsewhere.test)";
        assert!(shown(text).starts_with("`````text\n"));
    }
}
