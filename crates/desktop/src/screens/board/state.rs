//! Board screen state: scroll positions of the column row and of each column, the keyboard cursor,
//! the open column menu and the card settling after a drop.
//!
//! Owns: `BoardState`, `Settle`.
//! Entry points: held as `Tracklet::board_ui`.
//! Depends on: `columns::ColKey`.
//! Not allowed: rendering.
use super::columns::ColKey;
use gpui::{Pixels, Point, ScrollHandle};
use std::collections::HashMap;
use uuid::Uuid;

/// A dropped card gliding from where it was released into its slot.
#[derive(Clone, Copy)]
pub(crate) struct Settle {
    pub issue: Uuid,
    /// Release position minus slot position.
    pub offset: Point<Pixels>,
    /// Restarts the animation.
    pub generation: u64,
}

/// Scroll handles, cursor visibility and transient column UI of the board.
#[derive(Default)]
pub struct BoardState {
    /// Horizontal scroll of the row of columns.
    pub(crate) scroll: ScrollHandle,
    /// Vertical scroll of each column, by `ColKey::scroll_id` (the state id of status columns).
    pub(crate) columns: HashMap<Uuid, ScrollHandle>,
    /// True once the cursor was moved with the keyboard: only then a card is drawn as current.
    pub(crate) kbd_cursor: bool,
    /// Column whose `...` menu is open.
    pub(crate) menu: Option<ColKey>,
    pub(crate) settle: Option<Settle>,
    pub(crate) generation: u64,
}
