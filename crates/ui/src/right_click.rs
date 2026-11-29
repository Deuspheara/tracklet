//! Who answers a right click: an app menu, or the browser's own. The browser build asks after
//! each right click; the desktop build never does.
//! Owns: the claim for the click being handled. Entry points: `claim_right_click`,
//! `reset_right_click`, `right_click_claimed`. Not allowed: knowing which menu opened.

use std::cell::Cell;

thread_local! {
    static CLAIMED: Cell<bool> = const { Cell::new(false) };
}

/// An app menu answers this right click (it opens, or closes one): call it from every right-click
/// handler, or the browser's menu opens over yours.
pub fn claim_right_click() {
    CLAIMED.set(true);
}

/// A new right click starts: forget earlier claims.
pub fn reset_right_click() {
    CLAIMED.set(false);
}

/// Whether a menu claimed the right click since the last reset.
pub fn right_click_claimed() -> bool {
    CLAIMED.get()
}
