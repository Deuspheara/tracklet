//! The words of the server's mails in the reader's language, or else English. Translations live in
//! `i18n/` at the repository's root; `messages_gen` is written from them (`bun run i18n` in
//! `apps/web`).
//!
//! Owns: `Lang`, `fill`, the generated `Msg` constants. Entry points: `Lang::from_headers` (the
//! language of a request), `Lang::t`. Not allowed: wording of a particular mail (that is `mail`).
#[rustfmt::skip]
mod messages_gen;

use axum::http::{HeaderMap, header::ACCEPT_LANGUAGE};
pub use messages_gen::*;

/// One message, in every language of `LANGUAGES`, English first.
#[derive(Clone, Copy)]
pub struct Msg(&'static [&'static str]);

/// A language there are words for. The default is English.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Lang(usize);

impl Lang {
    /// What the sender of a request reads, from its `Accept-Language`.
    pub fn from_headers(headers: &HeaderMap) -> Lang {
        headers
            .get(ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
            .map_or_else(Lang::default, Lang::pick)
    }

    /// The language the list likes best among those there are words for: `fr-CA` reads French.
    pub fn pick(list: &str) -> Lang {
        let mut best = (0.0, 0);
        for item in list.split(',') {
            let mut parts = item.split(';');
            let tag = parts.next().unwrap_or_default().trim();
            let quality = match parts.find_map(|p| p.trim().strip_prefix("q=")) {
                Some(q) => q.parse::<f32>().unwrap_or(0.0),
                None => 1.0,
            };
            let code = tag.split('-').next().unwrap_or_default();
            let known = LANGUAGES.iter().position(|l| l.eq_ignore_ascii_case(code));
            // Of two liked alike, the one named first stays.
            if let Some(at) = known.filter(|_| quality > best.0) {
                best = (quality, at);
            }
        }
        Lang(best.1)
    }

    /// The code of the language (`en`, `fr`).
    pub fn code(self) -> &'static str {
        LANGUAGES[self.0]
    }

    /// `message` in this language.
    pub fn t(self, message: Msg) -> &'static str {
        message.0[self.0]
    }
}

/// `text` with each `{name}` replaced by its value. One pass: braces inside a value stay as they
/// are, so a workspace called `{email}` is not filled in again.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let found = values.iter().find_map(|(name, value)| {
            let after = rest[1..].strip_prefix(name)?.strip_prefix('}')?;
            Some((*value, after))
        });
        match found {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_liked_known_language_is_read_else_english() {
        for list in [
            "fr",
            "fr-CA,fr;q=0.9,en;q=0.8",
            "de, FR;q=0.5",
            "en;q=0.2, fr",
        ] {
            assert_eq!(Lang::pick(list).code(), "fr", "{list}");
        }
        for list in [
            "",
            "*",
            "de",
            "en-GB,fr;q=0.9",
            "fr;q=0",
            "fr;q=nonsense",
            "en, fr",
        ] {
            assert_eq!(Lang::pick(list).code(), "en", "{list}");
        }
    }

    #[test]
    fn values_are_filled_in_once() {
        let filled = fill("{a} and {b} {c} {", &[("a", "{b}"), ("b", "{a}")]);
        assert_eq!(filled, "{b} and {a} {c} {");
    }
}
