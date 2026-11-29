//! Text undo of a plain `TextInput` (Cmd-Z / Cmd-Shift-Z): snapshots grouped the way editors do
//! (a word of typing, a run of Backspace, one paste, one IME composition).
//! Rich editors keep their history in the document (`RichEvent::Undo`), not here.
//! Owns: `History`. Entry points: `History::record`, `TextInput::step_history`.
use super::*;

/// Most undo steps kept.
const LIMIT: usize = 200;

/// The input as it was before an edit.
#[derive(Clone)]
struct Snapshot {
    content: SharedString,
    selected: Range<usize>,
    reversed: bool,
}

/// What a group of merged edits is doing.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Type,
    Erase,
}

/// The group the next edit may join.
#[derive(Clone, Copy)]
struct Open {
    kind: Kind,
    /// Where the caret was left.
    at: usize,
    /// The last typed character was whitespace.
    space: bool,
}

#[derive(Default)]
pub(in crate::input) struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    open: Option<Open>,
}

impl History {
    /// Remember `content` / selection before `range` is replaced by `new`.
    pub(super) fn record(
        &mut self,
        content: &SharedString,
        selected: Range<usize>,
        reversed: bool,
        range: &Range<usize>,
        new: &str,
    ) {
        let removed = &content[range.clone()];
        if removed.is_empty() && new.is_empty() {
            return;
        }
        let one = |s: &str| s.graphemes(true).count() == 1;
        // Typing over a selection starts a word too.
        let kind = if one(new) && new != "\n" {
            Some(Kind::Type)
        } else if new.is_empty() && one(removed) {
            Some(Kind::Erase)
        } else {
            None
        };
        let space = new.chars().all(char::is_whitespace);
        let joins = self.open.zip(kind).is_some_and(|(o, k)| match k {
            // A new word starts a new step.
            Kind::Type => {
                o.kind == k && removed.is_empty() && o.at == range.start && (space || !o.space)
            }
            Kind::Erase => o.kind == k && (o.at == range.end || o.at == range.start),
        });
        if !joins {
            // Backspace and Delete select the grapheme first: restore the caret, not that.
            let (selected, reversed) = match kind {
                Some(Kind::Erase) if reversed => (range.end..range.end, false),
                Some(Kind::Erase) => (range.start..range.start, false),
                _ => (selected, reversed),
            };
            self.undo.push(Snapshot {
                content: content.clone(),
                selected,
                reversed,
            });
            if self.undo.len() > LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.open = kind.map(|kind| Open {
            kind,
            at: range.start + new.len(),
            space: kind == Kind::Type && space,
        });
    }
}

/// The single replacement turning `old` into `new`.
fn difference<'a>(old: &str, new: &'a str) -> (Range<usize>, &'a str) {
    let head: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let tail: usize = old[head..]
        .chars()
        .rev()
        .zip(new[head..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (head..old.len() - tail, &new[head..new.len() - tail])
}

impl TextInput {
    /// Undo (`redo` false) or redo one step of a plain input, telling the host what changed.
    pub(in crate::input) fn step_history(
        &mut self,
        redo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let h = &mut self.history;
        let (from, to) = if redo {
            (&mut h.redo, &mut h.undo)
        } else {
            (&mut h.undo, &mut h.redo)
        };
        let Some(next) = from.pop() else { return };
        to.push(Snapshot {
            content: self.content.clone(),
            selected: self.selected_range.clone(),
            reversed: self.selection_reversed,
        });
        h.open = None;
        let old = std::mem::replace(&mut self.content, next.content);
        self.selected_range = next.selected;
        self.selection_reversed = next.reversed;
        self.marked_range = None;
        self.preferred_x = None;
        window.notify_text_input_changed(&self.focus_handle);
        let new = self.content.clone();
        let (range, with) = difference(&old, &new);
        self.emit_change(range, with, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::difference;

    #[test]
    fn difference_is_the_smallest_replacement() {
        assert_eq!(difference("hello", "help"), (3..5, "p"));
        assert_eq!(difference("aaa", "aa"), (2..3, ""));
        assert_eq!(difference("", "é"), (0..0, "é"));
        assert_eq!(difference("été", "étè"), (3..5, "è"));
    }
}
