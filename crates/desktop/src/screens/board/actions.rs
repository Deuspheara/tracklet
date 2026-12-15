//! Board keyboard: moving the cursor between cards and columns (keeping it on screen) and moving
//! the cursor card up, down or across columns, with undo.
//!
//! Owns: `move_board_cursor`, `move_card`, the `board::*` key actions.
//! Entry points: `move_board_cursor` (from `select_delta`), `wire_board_actions` (root wiring).
//! Depends on: `state`, `columns`, `drop::place_card`.
use super::column::CARDS_TOP;
use super::columns::ColKey;
use super::props::{CARD_GAP, COL_CARD_CAP};
use super::*;
use gpui::{Div, Stateful, actions};

actions!(
    board,
    [
        ColumnLeft,
        ColumnRight,
        MoveCardUp,
        MoveCardDown,
        MoveCardLeft,
        MoveCardRight
    ]
);

/// Where the cursor goes from `at` (column, row) after moving `(dc, dr)` over columns holding
/// `lens` cards: rows clamp, empty columns are skipped, `None` start lands on the first card.
pub(super) fn step_cursor(
    lens: &[usize],
    at: Option<(usize, usize)>,
    dc: isize,
    dr: isize,
) -> Option<(usize, usize)> {
    let Some((c, r)) = at else {
        return lens.iter().position(|n| *n > 0).map(|c| (c, 0));
    };
    if dc == 0 {
        let r = (r as isize + dr).clamp(0, lens[c] as isize - 1);
        return Some((c, r as usize));
    }
    let mut next = c as isize + dc;
    while next >= 0 && (next as usize) < lens.len() {
        let n = next as usize;
        if lens[n] > 0 {
            return Some((n, r.min(lens[n] - 1)));
        }
        next += dc;
    }
    Some((c, r))
}

/// A column the keyboard can reach: its position in the row on screen, key and cards.
struct OpenColumn {
    child: usize,
    key: ColKey,
    cards: Vec<Uuid>,
}

impl Tracklet {
    /// The columns that are neither hidden nor collapsed.
    fn open_columns(&self, scope: &BoardScope) -> Vec<OpenColumn> {
        self.board_lists(scope)
            .into_iter()
            .filter(|(c, ids)| !self.column_shut(&scope.key, *c, ids.len()))
            .enumerate()
            .filter(|(_, (c, _))| !self.column_narrow(&scope.key, *c))
            .map(|(child, (key, ids))| OpenColumn {
                child,
                key,
                cards: ids.into_iter().take(COL_CARD_CAP).collect(),
            })
            .collect()
    }

    fn card_position(&self, columns: &[OpenColumn]) -> Option<(usize, usize)> {
        let id = self.current_id()?;
        columns
            .iter()
            .enumerate()
            .find_map(|(c, v)| v.cards.iter().position(|x| *x == id).map(|r| (c, r)))
    }

    /// Scroll so the card at `row` of `column` is on screen.
    fn reveal_card(&mut self, child: usize, key: ColKey, cards: &[Uuid], row: usize, cx: &App) {
        self.board_ui.scroll.scroll_to_item(child);
        // Cards out of sight are not laid out, so their place comes from the heights.
        let heights: Vec<f32> = cards[..=row]
            .iter()
            .map(|id| self.card_height(*id, cx).unwrap_or(100.))
            .collect();
        let handle = self.board_ui.columns.entry(key.scroll_id()).or_default();
        let view = f32::from(handle.bounds().size.height);
        if view <= 0. {
            return;
        }
        let top = CARDS_TOP + heights[..row].iter().map(|h| h + CARD_GAP).sum::<f32>();
        let bottom = top + heights[row];
        let offset = handle.offset();
        let at = -f32::from(offset.y);
        let next = if top < at {
            top
        } else if bottom > at + view {
            bottom - view
        } else {
            return;
        };
        handle.set_offset(gpui::point(offset.x, px(-next)));
    }

    /// Move the board cursor by `dc` columns or `dr` cards and scroll the card into view.
    pub(crate) fn move_board_cursor(&mut self, dc: isize, dr: isize, cx: &mut Context<Self>) {
        let Some(scope) = self.board_scope() else {
            return;
        };
        let columns = self.open_columns(&scope);
        // The first key press only reveals the cursor where it already is.
        let at = self.card_position(&columns);
        let (dc, dr) = if self.board_ui.kbd_cursor {
            (dc, dr)
        } else {
            (0, 0)
        };
        let lens: Vec<usize> = columns.iter().map(|c| c.cards.len()).collect();
        let Some((c, r)) = step_cursor(&lens, at, dc, dr) else {
            return;
        };
        let id = columns[c].cards[r];
        let Some(ix) = self.query.ids().iter().position(|x| *x == id) else {
            return;
        };
        self.cursor = ix;
        self.board_ui.kbd_cursor = true;
        self.reveal_card(columns[c].child, columns[c].key, &columns[c].cards, r, cx);
        let ids = self.query.ids().to_vec();
        self.sync.prefetch_focus(&ids, ix);
        cx.notify();
    }

    /// `Alt` / `Shift` + arrows: move the cursor card `dr` places in its column or `dc` columns
    /// over. Without a visible cursor the first press only shows it.
    pub(crate) fn move_card(&mut self, dc: isize, dr: isize, cx: &mut Context<Self>) {
        let Some(scope) = self.board_scope().filter(|_| self.detail.is_none()) else {
            return;
        };
        let columns = self.open_columns(&scope);
        let (Some((c, r)), true) = (self.card_position(&columns), self.board_ui.kbd_cursor) else {
            return self.move_board_cursor(0, 0, cx);
        };
        let issue = columns[c].cards[r];
        let to = (c as isize + dc).clamp(0, columns.len() as isize - 1) as usize;
        let others = columns[to].cards.iter().filter(|x| **x != issue).count();
        let row = (r as isize + dr).clamp(0, others as isize) as usize;
        if to == c && row == r {
            return;
        }
        let (child, key) = (columns[to].child, columns[to].key);
        self.place_card(issue, key, row, true, cx);
        if let Some(scope) = self.board_scope()
            && let Some(to) = self.open_columns(&scope).iter().find(|c| c.key == key)
            && !to.cards.is_empty()
        {
            let row = row.min(to.cards.len() - 1);
            self.reveal_card(child, key, &to.cards, row, cx);
        }
    }

    /// Left / Right between board columns (Up / Down go through `select_delta`) and card moves.
    pub(crate) fn wire_board_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &ColumnLeft, _, cx| this.move_board_cursor(-1, 0, cx)))
            .on_action(cx.listener(|this, _: &ColumnRight, _, cx| this.move_board_cursor(1, 0, cx)))
            .on_action(cx.listener(|this, _: &MoveCardUp, _, cx| this.move_card(0, -1, cx)))
            .on_action(cx.listener(|this, _: &MoveCardDown, _, cx| this.move_card(0, 1, cx)))
            .on_action(cx.listener(|this, _: &MoveCardLeft, _, cx| this.move_card(-1, 0, cx)))
            .on_action(cx.listener(|this, _: &MoveCardRight, _, cx| this.move_card(1, 0, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::step_cursor;

    #[test]
    fn step_cursor_clamps_rows_and_skips_empty_columns() {
        let lens = [0, 3, 0, 1];
        assert_eq!(step_cursor(&lens, None, 0, 1), Some((1, 0)));
        assert_eq!(step_cursor(&lens, Some((1, 2)), 0, 1), Some((1, 2)));
        assert_eq!(step_cursor(&lens, Some((1, 0)), 0, -1), Some((1, 0)));
        assert_eq!(step_cursor(&lens, Some((1, 2)), 1, 0), Some((3, 0)));
        assert_eq!(step_cursor(&lens, Some((3, 0)), 1, 0), Some((3, 0)));
        assert_eq!(step_cursor(&lens, Some((1, 1)), -1, 0), Some((1, 1)));
        assert_eq!(step_cursor(&[0, 0], None, 0, 1), None);
    }
}
