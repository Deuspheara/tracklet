//! Selecting with the mouse by more than a character: a double click takes the word, a triple
//! click the line, and dragging on keeps whole words or lines.
//! Owns: `Unit`, `word_at`, `line_at`, `TextInput::{select_unit, drag_units}`.
use super::*;

/// What a click selects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::input) enum Unit {
    Word,
    Line,
}

/// The word (or run of spaces or punctuation) at byte `at`. Between a word and what follows it,
/// the word: a click on the right half of its last letter lands there.
pub(super) fn word_at(text: &str, at: usize) -> Range<usize> {
    let is_word = |s: &str| s.chars().any(char::is_alphanumeric);
    let mut before: Option<(usize, &str)> = None;
    for (start, part) in text.split_word_bound_indices() {
        let end = start + part.len();
        if at < end {
            return match before {
                Some((b, word)) if at == start && is_word(word) && !is_word(part) => b..start,
                _ => start..end,
            };
        }
        before = Some((start, part));
    }
    before.map_or(0..0, |(start, part)| start..start + part.len())
}

/// The line at byte `at`, without its line break.
pub(super) fn line_at(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    start..end
}

impl TextInput {
    fn unit_at(&self, unit: Unit, at: usize) -> Range<usize> {
        match unit {
            Unit::Word => word_at(&self.content, at),
            Unit::Line => line_at(&self.content, at),
        }
    }

    /// Select the `unit` at byte `at` and remember it as the start of a drag.
    pub(super) fn select_unit(
        &mut self,
        unit: Unit,
        at: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.unit_at(unit, at);
        self.drag_from = Some((unit, range.clone()));
        self.move_to(range.start, window, cx);
        self.select_to(range.end, window, cx);
    }

    /// Drag to byte `at` after [`Self::select_unit`]: the first unit stays selected, and whole
    /// units are added towards the pointer.
    pub(super) fn drag_units(
        &mut self,
        unit: Unit,
        first: Range<usize>,
        at: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let here = self.unit_at(unit, at);
        let (anchor, head) = if at < first.start {
            (first.end, here.start)
        } else {
            (first.start, here.end.max(first.end))
        };
        self.move_to(anchor, window, cx);
        self.select_to(head, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{line_at, word_at};

    #[test]
    fn a_word_is_found_from_inside_and_from_its_end() {
        let t = "fix the crash, now";
        assert_eq!(&t[word_at(t, 0)], "fix");
        assert_eq!(&t[word_at(t, 5)], "the");
        assert_eq!(&t[word_at(t, 7)], "the", "right after its last letter");
        assert_eq!(&t[word_at(t, 13)], "crash", "before the comma");
        assert_eq!(&t[word_at(t, t.len())], "now");
        assert_eq!(word_at("", 0), 0..0);
        let t = "élan  vital";
        assert_eq!(&t[word_at(t, 3)], "élan");
        assert_eq!(&t[word_at(t, 6)], "  ", "spaces are taken together");
    }

    #[test]
    fn a_line_excludes_its_break() {
        let t = "one\ntwo\n\nfour";
        assert_eq!(&t[line_at(t, 1)], "one");
        assert_eq!(&t[line_at(t, 3)], "one");
        assert_eq!(&t[line_at(t, 4)], "two");
        assert_eq!(&t[line_at(t, 8)], "");
        assert_eq!(&t[line_at(t, t.len())], "four");
    }
}
