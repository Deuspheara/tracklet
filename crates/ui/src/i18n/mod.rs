//! Words in the user's language, or else English. Translations live in `i18n/` at the
//! repository's root; `messages_gen` is written from them (`bun run i18n` in `apps/web`) with the
//! ones this crate says (`mac-ui.json`). The app's own words use the same `Msg` and language.
//!
//! Owns: the chosen language, `t`, `fill`, the generated `Msg` constants.
//! Entry points: `choose` (once, at start-up), `t`, `code`.
//! Not allowed: rendering, reading the system's settings (`platform::preferred_languages`).
#[rustfmt::skip]
mod messages_gen;

pub use messages_gen::*;
use std::sync::OnceLock;

/// Index into `LANGUAGES`; unset is English, so tests and captures do not depend on the machine.
static CHOSEN: OnceLock<usize> = OnceLock::new();

/// One message, in every language of `LANGUAGES`, English first.
#[derive(Clone, Copy)]
pub struct Msg(pub &'static [&'static str]);

impl Msg {
    /// The English words, whatever the language in use: what a search also accepts.
    pub fn english(self) -> &'static str {
        self.read_in(0)
    }

    fn read_in(self, language: usize) -> &'static str {
        self.0[language]
    }
}

/// The first of the reader's languages that there are words for: `fr-CA` reads French.
fn pick(preferred: &[String]) -> usize {
    preferred
        .iter()
        .find_map(|tag| {
            let code = tag.split(['-', '_']).next().unwrap_or_default();
            LANGUAGES.iter().position(|l| l.eq_ignore_ascii_case(code))
        })
        .unwrap_or(0)
}

/// Fix the language for this run. Later calls change nothing.
pub fn choose(preferred: &[String]) {
    let _ = CHOSEN.set(pick(preferred));
}

fn chosen() -> usize {
    CHOSEN.get().copied().unwrap_or(0)
}

/// The code of the language in use (`en`, `fr`).
pub fn code() -> &'static str {
    LANGUAGES[chosen()]
}

/// `message` in the language in use.
pub fn t(message: Msg) -> &'static str {
    message.read_in(chosen())
}

/// `text` with `{name}` replaced by `value`.
pub fn fill(text: &str, name: &str, value: impl std::fmt::Display) -> String {
    text.replace(&format!("{{{name}}}"), &value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_first_known_language_is_read_else_english() {
        let french = pick(&tags(&["fr-CA"]));
        assert_eq!(LANGUAGES[french], "fr");
        assert_eq!(pick(&tags(&["de-DE", "fr_FR", "en"])), french);
        for list in [&["en-GB", "fr"][..], &["de"], &[]] {
            assert_eq!(LANGUAGES[pick(&tags(list))], "en", "{list:?}");
        }
    }

    #[test]
    fn a_message_is_read_in_each_language_and_filled() {
        let french = pick(&tags(&["fr"]));
        assert_eq!(t(MAC_UI_TODAY), "Today");
        assert_eq!(MAC_UI_TODAY.read_in(french), "Aujourd’hui");
        assert_eq!(MAC_UI_TODAY.english(), "Today");
        assert_eq!(fill(t(MAC_UI_N_LABELS), "count", 3), "3 labels");
    }
}
