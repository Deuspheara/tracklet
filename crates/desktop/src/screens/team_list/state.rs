//! List interaction state: collapsed groups, the keyboard cursor on a group header, the selection
//! anchor, rows folding open or shut and the anchor of an inline property picker.
//!
//! Owns: `ListUi`.
//! Entry points: held as `Tracklet::list_ui`.
//! Depends on: `services::list_prefs`, `data::GroupKey`.
//! Not allowed: rendering.
use crate::data::GroupKey;
use crate::services::list_prefs::{ListPrefs, is_in, set_in};
use gpui::{Bounds, Pixels};
use std::collections::{BTreeSet, HashSet};
use uuid::Uuid;

/// Everything the issue list remembers between frames (the board keeps its own in `BoardState`).
#[derive(Default)]
pub struct ListUi {
    /// Indentation of nested sub-issue rows.
    pub depth: std::collections::HashMap<uuid::Uuid, usize>,
    /// Collapsed groups and board column layout, written to disk by the real app.
    pub(crate) prefs: ListPrefs,
    /// `prefs` was read from disk.
    pub(crate) loaded: bool,
    /// Collapsed header holding the keyboard cursor. Counts only while `Tracklet::cursor` is past
    /// the last issue (see `Tracklet::header_cursor`).
    pub(crate) header: Option<GroupKey>,
    /// Where a range selection starts.
    pub(crate) anchor: Option<Uuid>,
    /// The selection a range grows from (what was selected before the range started).
    pub(crate) base: BTreeSet<Uuid>,
    /// Rows of a group that is closing, still listed while their slots shrink.
    pub(crate) closing: HashSet<Uuid>,
    /// Rows of a group that just opened, growing into place.
    pub(crate) opening: HashSet<Uuid>,
    /// Distinguishes successive fold animations (and their cleanup timers).
    pub(crate) generation: u64,
    /// The cursor's last visible place, so skipping a collapsed group keeps its direction.
    pub(crate) last_visible: usize,
    /// Window bounds of the property the open picker was clicked from.
    pub(crate) picker_anchor: Option<Bounds<Pixels>>,
}

impl ListUi {
    /// Whether the group `key` of the view `route` is collapsed.
    pub(crate) fn is_folded(&self, route: &str, key: GroupKey) -> bool {
        is_in(&self.prefs.folded, route, &key.slug())
    }

    /// Collapse or expand a group of a view; true when it changed.
    pub(crate) fn set_folded(&mut self, route: &str, key: GroupKey, folded: bool) -> bool {
        set_in(&mut self.prefs.folded, route, &key.slug(), folded)
    }

    /// Whether the view `route` has any collapsed group.
    pub(crate) fn any_folded(&self, route: &str) -> bool {
        self.prefs.folded.contains_key(route)
    }

    /// Forget the range anchor (plain cursor moves, cleared selection).
    pub(crate) fn drop_anchor(&mut self) {
        self.anchor = None;
        self.base.clear();
    }
}
