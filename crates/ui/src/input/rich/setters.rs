//! Rich-text configuration and queries on `TextInput` (enable rich mode, styles, content, remote
//! cursors, mention candidates, selection / block lookup).
use super::*;

impl TextInput {
    // ---- public rich API -----------------------------------------------------------------
    /// Enable rich text editing (marks, blocks, shortcuts, menus).
    pub fn set_rich(&mut self, rich: bool) {
        self.rich = rich;
    }

    /// Push styles for the *current* text. Ignored when `text` differs (an intermediate state
    /// of a multi-event edit); the final push wins.
    pub fn set_styles(
        &mut self,
        text: &str,
        runs: Vec<Run>,
        blocks: Vec<Block>,
        cx: &mut Context<Self>,
    ) {
        if self.content.as_ref() != text {
            return;
        }
        if self.runs != runs || self.blocks != blocks {
            self.runs = runs;
            self.blocks = blocks;
            cx.notify();
        }
    }

    /// Replace the content with styles (remote change), keeping the caret near where it was.
    pub fn set_rich_text(
        &mut self,
        text: &str,
        runs: Vec<Run>,
        blocks: Vec<Block>,
        cx: &mut Context<Self>,
    ) {
        let keep = self.selected_range.clone();
        self.content = text.to_string().into();
        let clamp = |mut i: usize, s: &str| {
            i = i.min(s.len());
            while !s.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        self.selected_range = clamp(keep.start, text)..clamp(keep.end, text);
        self.marked_range = None;
        self.runs = runs;
        self.blocks = blocks;
        cx.notify();
    }

    /// Replace the remote collaborator cursors.
    pub fn set_remote_cursors(&mut self, cursors: Vec<RemoteCursor>, cx: &mut Context<Self>) {
        if self.remote != cursors {
            self.remote = cursors;
            cx.notify();
        }
    }

    /// Replace the candidates offered by the `@` menu.
    pub fn set_mention_candidates(&mut self, c: Vec<MentionCandidate>) {
        self.candidates = c;
    }

    /// Select `range` (bytes of the text), as far as it still fits.
    pub fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let at = |mut i: usize| {
            i = i.min(self.content.len());
            while !self.content.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        self.selected_range = at(range.start)..at(range.end);
        self.selection_reversed = false;
        cx.notify();
    }

    /// Current selection as byte range.
    pub fn selection(&self) -> Range<usize> {
        self.selected_range.clone()
    }

    /// Block of the line holding byte `off`.
    pub fn block_at(&self, off: usize) -> Block {
        let n = self.content[..off.min(self.content.len())]
            .matches('\n')
            .count();
        self.blocks.get(n).copied().unwrap_or_default()
    }

    pub(in crate::input) fn line_bounds(&self, off: usize) -> Range<usize> {
        let off = off.min(self.content.len());
        let s = self.content[..off].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let e = self.content[off..]
            .find('\n')
            .map(|i| off + i)
            .unwrap_or(self.content.len());
        s..e
    }
}
