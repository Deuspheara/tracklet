//! Board data types and layout constants: `CardProps`, `CardData`, `BoardFrame`, `CardMarks`, column/card metrics.
//!
//! Owns: the plain data a board render passes between `mod`, `column` and `card`.
//! Entry points: `CardProps` (written by the display popover).
//! Depends on: `view::RowData`.
use super::columns::ColKey;
use super::drag::DragView;
use super::*;

/// Cards rendered per column (the board is not virtualised).
pub(super) const COL_CARD_CAP: usize = 80;
/// Card width in px.
pub(super) const CARD_W: f32 = 322.;
/// Padding inside a column in px.
pub(super) const COL_PAD: f32 = 7.;
/// Gap between columns in px.
pub(super) const COL_GAP: f32 = 12.;
/// Gap between cards in a column in px.
pub(super) const CARD_GAP: f32 = 8.;
/// Width of a collapsed column in px.
pub(super) const NARROW_W: f32 = 40.;
/// Width of the hidden-columns strip in px.
pub(super) const HIDDEN_W: f32 = 208.;
/// Distance from an edge within which a dragged card scrolls the board, in px.
pub(super) const EDGE_ZONE: f32 = 48.;
/// Fastest edge scroll in px per frame.
pub(super) const EDGE_SPEED: f32 = 12.;

/// Which properties a board card shows (the Display popover writes these).
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct CardProps {
    pub id: bool,
    pub status: bool,
    pub assignee: bool,
    pub priority: bool,
    pub project: bool,
    pub labels: bool,
    pub due: bool,
    pub sub_issues: bool,
    pub updated: bool,
    pub time_in_status: bool,
}

impl Default for CardProps {
    fn default() -> Self {
        Self {
            id: true,
            status: true,
            assignee: true,
            priority: true,
            project: true,
            labels: true,
            due: true,
            sub_issues: true,
            updated: false,
            time_in_status: false,
        }
    }
}

/// Transient states of one card.
#[derive(Clone, Copy, Default)]
pub(crate) struct CardMarks {
    /// The keyboard cursor is on it.
    pub cursor: bool,
    /// Column and position, so a drag knows where it started (`None`: not draggable).
    pub origin: Option<(ColKey, usize)>,
}

/// Everything a column needs besides its own cards (computed once per board render).
pub(super) struct BoardFrame {
    pub props: CardProps,
    /// Under which name the board's hidden and collapsed columns are remembered.
    pub key: String,
    /// The card drag in flight.
    pub drag: Option<DragView>,
    /// The issue drawn as the keyboard cursor, if the keyboard moved it.
    pub cursor: Option<Uuid>,
}

/// Pool data of one card (row data plus parent / project / labels / sub-issue progress).
#[derive(Clone)]
pub(crate) struct CardData {
    pub rd: RowData,
    pub parent: Option<(String, String)>,
    pub project: Option<(String, Hsla, &'static str)>,
    pub labels: Vec<(String, Hsla)>,
    pub sub: Option<(usize, usize)>,
    pub state: Uuid,
}
