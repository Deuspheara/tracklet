//! Keeps the keyboard cursor of a scrolling list (palette, picker, menu) on screen.
//!
//! Owns: `ListReveal`.
//! Entry points: `ListReveal::follow` (from the list's render), `ListReveal::handle`.
//! Depends on: nothing.
//! Not allowed: rendering.
use gpui::ScrollHandle;
use std::cell::Cell;

/// Scroll position of one list and the cursor it last scrolled to.
#[derive(Default)]
pub struct ListReveal {
    pub(crate) handle: ScrollHandle,
    seen: Cell<Option<usize>>,
}

impl ListReveal {
    /// Scroll `row` (index among the list's direct children) into view when the cursor `sel`
    /// differs from the last call; otherwise leave the wheel in charge.
    pub(crate) fn follow(&self, sel: usize, row: usize) {
        if self.seen.replace(Some(sel)) != Some(sel) {
            self.handle.scroll_to_item(row);
        }
    }
}
