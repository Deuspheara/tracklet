//! Multi-selection of issues: checkbox and modifier clicks, ranges from an anchor, Shift-arrows and
//! select-all, over exactly the issues the list or board shows.
//!
//! Owns: `click_select`, `toggle_selected`, `extend_selection`, `select_all_issues`,
//! `selection_order`.
//! Entry points: rows and cards (`click_select`), `list::*` keys.
//! Depends on: `state::ListUi`, the board's column order.
use super::*;
use gpui::Modifiers;

/// The ids from `a` to `b` (inclusive, either direction) in `order`; just `b` when `a` is not
/// listed.
pub(super) fn range_of(order: &[Uuid], a: Uuid, b: Uuid) -> Vec<Uuid> {
    let at = |id| order.iter().position(|x| *x == id);
    match (at(a), at(b)) {
        (Some(i), Some(j)) => order[i.min(j)..=i.max(j)].to_vec(),
        (None, Some(j)) => vec![order[j]],
        _ => vec![],
    }
}

impl Tracklet {
    /// Issues a range or select-all may reach, in on-screen order.
    pub(crate) fn selection_order(&self) -> Vec<Uuid> {
        if self.showing_board() {
            return self.board_order();
        }
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Issue(id) if !self.list_ui.closing.contains(id) => Some(*id),
                _ => None,
            })
            .collect()
    }

    /// Add or remove one issue; it becomes the anchor of the next range.
    pub(crate) fn toggle_selected(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if !self.multi.remove(&id) {
            self.multi.insert(id);
        }
        self.list_ui.anchor = Some(id);
        self.list_ui.base = self.multi.clone();
        cx.notify();
    }

    /// Select everything from the anchor to `id`, replacing the previous range.
    fn select_range_to(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let order = self.selection_order();
        let anchor = match self.list_ui.anchor {
            Some(a) if order.contains(&a) => a,
            _ => {
                self.list_ui.anchor = Some(id);
                self.list_ui.base = self.multi.clone();
                id
            }
        };
        let mut sel = self.list_ui.base.clone();
        sel.extend(range_of(&order, anchor, id));
        self.multi = sel;
        cx.notify();
    }

    /// A click on an issue with modifiers: Shift selects a range, Cmd toggles. False for a plain
    /// click (which only moves the range anchor).
    pub(crate) fn click_select(&mut self, id: Uuid, m: Modifiers, cx: &mut Context<Self>) -> bool {
        if m.shift {
            self.select_range_to(id, cx);
        } else if m.platform || m.control {
            self.toggle_selected(id, cx);
        } else {
            self.list_ui.anchor = Some(id);
            self.list_ui.base = self.multi.clone();
            return false;
        }
        true
    }

    /// `Shift-Up` / `Shift-Down`: grow or shrink the range from the anchor with the cursor.
    pub(crate) fn extend_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.showing_board() || matches!(self.view, View::Inbox) || self.detail.is_some() {
            return;
        }
        let here = self.current_id().filter(|_| self.row_visible(self.cursor));
        if self.list_ui.anchor.is_none_or(|a| !self.multi.contains(&a)) {
            self.list_ui.anchor = here;
            self.list_ui.base = self.multi.clone();
        }
        // Rows only: a collapsed header in the way is skipped.
        let order = self.selection_order();
        let next = match here.and_then(|h| order.iter().position(|x| *x == h)) {
            Some(i) => order.get((i as isize + delta).max(0) as usize).copied(),
            None => {
                self.move_cursor(delta, cx);
                self.current_id()
            }
        };
        let Some(next) = next.or(here) else { return };
        if let Some(q) = self.query.ids().iter().position(|x| *x == next) {
            self.cursor = q;
            self.list_ui.header = None;
            if let Some(p) = self.issue_pos.get(q) {
                self.list_state.scroll_to_reveal_item(*p);
            }
        }
        if self.list_ui.anchor.is_none() {
            self.list_ui.anchor = Some(next);
        }
        self.select_range_to(next, cx);
    }

    /// `Cmd-A`: every issue the page shows.
    pub(crate) fn select_all_issues(&mut self, cx: &mut Context<Self>) {
        if matches!(self.view, View::Inbox) || self.detail.is_some() {
            return;
        }
        self.multi = self.selection_order().into_iter().collect();
        self.list_ui.drop_anchor();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_of_runs_either_way_and_survives_a_missing_anchor() {
        let ids: Vec<Uuid> = (1..=4).map(Uuid::from_u128).collect();
        assert_eq!(range_of(&ids, ids[1], ids[2]), ids[1..=2]);
        assert_eq!(range_of(&ids, ids[3], ids[0]), ids);
        assert_eq!(range_of(&ids, Uuid::nil(), ids[2]), vec![ids[2]]);
        assert!(range_of(&ids, ids[0], Uuid::nil()).is_empty());
    }
}
