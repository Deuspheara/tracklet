//! Keys that move, select and delete by more than a character: words, to the edge of a line and
//! to the ends of the text, as native macOS fields do.
//! Owns: `TextInput::{word_left, word_right, select_word_*, select_home, select_end, doc_*,
//! delete_word_*, delete_to_line_start}`.
use super::*;

impl TextInput {
    /// Start of the word before `at`.
    fn word_before(&self, at: usize) -> usize {
        self.content[..at]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    /// End of the word after `at`.
    fn word_after(&self, at: usize) -> usize {
        self.content[at..]
            .unicode_word_indices()
            .next()
            .map_or(self.content.len(), |(i, w)| at + i + w.len())
    }

    pub(super) fn line_start(&self, at: usize) -> usize {
        self.content[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    pub(super) fn line_end(&self, at: usize) -> usize {
        self.content[at..]
            .find('\n')
            .map_or(self.content.len(), |i| at + i)
    }

    pub(in crate::input) fn word_left(
        &mut self,
        _: &WordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(self.word_before(self.cursor_offset()), window, cx);
    }

    pub(in crate::input) fn word_right(
        &mut self,
        _: &WordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(self.word_after(self.cursor_offset()), window, cx);
    }

    pub(in crate::input) fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.word_before(self.cursor_offset()), window, cx);
    }

    pub(in crate::input) fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.word_after(self.cursor_offset()), window, cx);
    }

    pub(in crate::input) fn select_home(
        &mut self,
        _: &SelectHome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.line_start(self.cursor_offset()), window, cx);
    }

    pub(in crate::input) fn select_end(
        &mut self,
        _: &SelectEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.line_end(self.cursor_offset()), window, cx);
    }

    /// The first or last byte, extending the selection or not. A single-line field leaves these
    /// keys to the list around it unless it selects.
    fn go_to_edge(&mut self, end: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline && !select {
            cx.propagate();
            return;
        }
        let at = if end { self.content.len() } else { 0 };
        if select {
            self.select_to(at, window, cx);
        } else {
            self.move_to(at, window, cx);
        }
    }

    pub(in crate::input) fn doc_start(
        &mut self,
        _: &DocStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to_edge(false, false, window, cx);
    }

    pub(in crate::input) fn doc_end(
        &mut self,
        _: &DocEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to_edge(true, false, window, cx);
    }

    pub(in crate::input) fn select_doc_start(
        &mut self,
        _: &SelectDocStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to_edge(false, true, window, cx);
    }

    pub(in crate::input) fn select_doc_end(
        &mut self,
        _: &SelectDocEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to_edge(true, true, window, cx);
    }

    /// Delete from the caret to `target`, or just the selection when there is one.
    fn erase_to(&mut self, target: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            if target == self.cursor_offset() {
                return;
            }
            self.select_to(target, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    pub(in crate::input) fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.cursor_offset();
        // At the start of a line this removes the break (or the block), as Backspace does.
        if self.selected_range.is_empty() && at == self.line_start(at) {
            return self.backspace(&Backspace, window, cx);
        }
        let target = self.word_before(at).max(self.line_start(at));
        self.erase_to(target, window, cx);
    }

    pub(in crate::input) fn delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.erase_to(self.word_after(self.cursor_offset()), window, cx);
    }

    pub(in crate::input) fn delete_to_line_start(
        &mut self,
        _: &DeleteToLineStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.cursor_offset();
        if self.selected_range.is_empty() && at == self.line_start(at) {
            return self.backspace(&Backspace, window, cx);
        }
        self.erase_to(self.line_start(at), window, cx);
    }
}
