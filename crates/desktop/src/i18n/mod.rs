//! The app's words in the user's language, or else English. `messages_gen` is written from `i18n/`
//! at the repository's root (`bun run i18n` in `apps/web`); the language and `t` come from `ui`.
//!
//! Owns: the generated `Msg` constants of the app.
//! Entry points: `choose` (once, at start-up), `t`, `fill`, `counted`, `code`.
//! Not allowed: rendering, reading the system's settings (`platform::preferred_languages`).
#[rustfmt::skip]
mod messages_gen;

pub use messages_gen::*;
pub use ui::i18n::{Msg, choose, code, fill, t};

/// `one` for a single thing, else `other` with its `{count}`.
pub fn counted(n: usize, one: Msg, other: Msg) -> String {
    fill(t(if n == 1 { one } else { other }), "count", n)
}
