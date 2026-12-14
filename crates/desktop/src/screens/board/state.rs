//! Board screen state: scroll positions of the column row and of each column, the keyboard cursor,
//! the open column menu and the card settling after a drop.
//!
//! Owns: `BoardState`, `Settle`.
//! Entry points: held as `Tracklet::board_ui`.
//! Depends on: `columns::ColKey`.
//! Not allowed: rendering.
use super::columns::ColKey;
use super::props::CardProps;
use gpui::{Pixels, Point, ScrollHandle};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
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

/// The columns of a board with their issues, as `board_lists` returns them.
pub(super) type Lists = Vec<(ColKey, Vec<Uuid>)>;

/// What the last built lists stand for: they are good while this stays the same.
#[derive(PartialEq)]
pub(super) struct ListsKey {
    pub data: u64,
    pub board: String,
    pub teams: Vec<Uuid>,
    pub grouping: crate::data::Grouping,
    pub lanes: Option<crate::data::Grouping>,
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
    /// Vertical and horizontal scroll of the swimlanes.
    pub(crate) lanes: ScrollHandle,
    /// Cards whose recorded bounds still give their height; the others must be laid out again.
    pub(super) measured: HashSet<Uuid>,
    /// The card look the heights in `measured` were taken with.
    pub(super) measured_as: Option<(CardProps, Pixels)>,
    /// The lists last built: filtering and sorting every issue on each redraw is too slow.
    pub(super) lists: RefCell<Option<(ListsKey, Rc<Lists>)>>,
}

impl BoardState {
    /// The card of `issue` may no longer have the height it was drawn with.
    pub(crate) fn remeasure(&mut self, issue: Uuid) {
        self.measured.remove(&issue);
    }

    /// Every card may have changed (names of labels, projects, people).
    pub(crate) fn remeasure_all(&mut self) {
        self.measured.clear();
    }
}
