//! Rich-text inline marks and blocks: toggling bold / italic / code / strike / link and block kinds,
//! emitting `RichEvent::Format` / `RichEvent::Block` for the app-side CRDT.
use super::*;

impl TextInput {
    pub(in crate::input) fn attrs_before(&self, off: usize) -> Attrs {
        if off == 0 {
            return Attrs::default();
        }
        self.runs
            .iter()
            .find(|r| r.range.start < off && off <= r.range.end)
            .map(|r| r.attrs.clone())
            .unwrap_or_default()
    }

    pub(in crate::input) fn covered(
        &self,
        range: &Range<usize>,
        pred: impl Fn(&Attrs) -> bool,
    ) -> bool {
        let mut n = 0;
        for r in &self.runs {
            if pred(&r.attrs) {
                let (a, b) = (r.range.start.max(range.start), r.range.end.min(range.end));
                if a < b {
                    n += b - a;
                }
            }
        }
        // newlines carry no inline mark in practice: ignore them
        let nl = self.content[range.clone()].matches('\n').count();
        n + nl >= range.len() && range.len() > nl
    }

    pub(in crate::input) fn mark_is_on(attrs: &Attrs, m: &Mark) -> bool {
        match m {
            Mark::Bold => attrs.bold,
            Mark::Italic => attrs.italic,
            Mark::Strike => attrs.strike,
            Mark::Code => attrs.code,
            Mark::Link(_) => attrs.link.is_some(),
        }
    }

    pub(in crate::input) fn toggle_mark(&mut self, m: Mark, cx: &mut Context<Self>) {
        if !self.rich {
            return;
        }
        let sel = self.selected_range.clone();
        if sel.is_empty() {
            let now = self
                .typing
                .iter()
                .find(|(k, _)| std::mem::discriminant(k) == std::mem::discriminant(&m))
                .map(|(_, on)| *on)
                .unwrap_or_else(|| Self::mark_is_on(&self.attrs_before(sel.start), &m));
            self.typing
                .retain(|(k, _)| std::mem::discriminant(k) != std::mem::discriminant(&m));
            self.typing.push((m, !now));
            cx.notify();
            return;
        }
        let all = self.covered(&sel, |a| Self::mark_is_on(a, &m));
        cx.emit(RichEvent::Format {
            range: sel,
            mark: m,
            on: !all,
        });
    }

    pub(in crate::input) fn toggle_link(&mut self, cx: &mut Context<Self>) {
        let sel = self.selected_range.clone();
        if !self.rich || sel.is_empty() {
            return;
        }
        if self.covered(&sel, |a| a.link.is_some()) {
            cx.emit(RichEvent::Format {
                range: sel,
                mark: Mark::Link(String::new()),
                on: false,
            });
        } else if let Some(url) = cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .filter(|t| looks_like_url(t))
        {
            cx.emit(RichEvent::Format {
                range: sel,
                mark: Mark::Link(url.trim().to_string()),
                on: true,
            });
        } else {
            cx.emit(RichEvent::LinkRequest(sel));
        }
    }

    pub(in crate::input) fn toggle_block(&mut self, target: Block, cx: &mut Context<Self>) {
        if !self.rich {
            return;
        }
        let sel = self.selected_range.clone();
        let first = self.block_at(sel.start);
        let to = if first == target || (target == Block::Todo && first == Block::Done) {
            Block::Paragraph
        } else {
            target
        };
        let mut off = self.line_bounds(sel.start).start;
        loop {
            cx.emit(RichEvent::SetBlock { at: off, block: to });
            let end = self.line_bounds(off).end;
            if end >= sel.end.max(sel.start) || end >= self.content.len() {
                break;
            }
            off = end + 1;
        }
    }

    /// Delete `range` (bytes) as one tracked edit.
    pub(in crate::input) fn delete_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        if range.is_empty() {
            return;
        }
        self.content = (self.content[..range.start].to_owned() + &self.content[range.end..]).into();
        self.selected_range = range.start..range.start;
        self.emit_change(range, "", cx);
    }
}
