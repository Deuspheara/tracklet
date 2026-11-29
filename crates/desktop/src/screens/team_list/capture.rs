//! Capture-only states of the list and board (`just capture <route> <theme> <state>`): collapsed
//! groups, collapsed and hidden board columns, an open column menu.
//!
//! Owns: `lists_capture`. Called from `harness/capture/states.rs`. Not allowed: used outside
//! captures.
use super::*;

impl Tracklet {
    /// Apply a list or board state; false when `state` is not one of ours.
    pub(crate) fn lists_capture(&mut self, state: &str, cx: &mut Context<Self>) -> bool {
        match state {
            "groups-collapsed" => {
                let keys: Vec<GroupKey> =
                    self.items.iter().filter_map(actions::header_key).collect();
                for key in keys.into_iter().step_by(2) {
                    self.set_group_folded(key, true, cx);
                }
                // The settled look: nothing left sliding.
                self.list_ui.closing.clear();
                self.rebuild_items();
                KBD_NAV.store(true, Ordering::Relaxed);
            }
            "board-columns" => self.capture_board_columns(false),
            "board-menu" => self.capture_board_columns(true),
            _ => return false,
        }
        cx.notify();
        true
    }
}
