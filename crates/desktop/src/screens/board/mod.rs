//! Board screen: kanban columns (workflow states, or assignee / priority / project) with draggable
//! issue cards.
//!
//! Owns: `render_issues`, `render_board`; children: `scope` (whose issues and statuses), `state` (scroll, cursor, menu, settle), `columns` (column keys
//! and their cards), `actions` (keyboard movement and moving cards), `column`, `card` (+ `ghost`),
//! `drag` (drag-and-drop state, drop slot, edge auto-scroll), `drop` (placing a card), `slot`
//! (placeholder and settle motion), `menu` (column menu, collapsed and hidden columns), `props`.
//! Entry points: `Tracklet::render_issues`, `CardProps`, `CardData`, `BoardState`.
//! Depends on: `filters` (display options), `empty_states` (empty column).
use super::*;

mod actions;
mod card;
mod column;
mod columns;
mod drag;
mod drop;
mod ghost;
mod lanes;
mod menu;
mod props;
mod scope;
mod slot;
mod state;

#[cfg(test)]
pub(crate) use columns::ColKey;
use props::{BoardFrame, COL_GAP};
pub(crate) use props::{CardData, CardProps};
pub(crate) use scope::BoardScope;
pub use state::BoardState;

impl Tracklet {
    /// The page's issues in its layout: the board, or the shared list.
    pub(crate) fn render_issues(&mut self, cx: &mut Context<Self>) -> AnyElement {
        match self.board_scope() {
            Some(scope) => self.render_board(scope, cx),
            None => self.render_team_list(cx),
        }
    }

    /// Kanban board: a horizontally scrolling row of columns.
    fn render_board(&mut self, scope: BoardScope, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_list_prefs();
        let dp = self.fx.display.props;
        let props = CardProps {
            id: dp.id,
            status: dp.status,
            assignee: dp.assignee,
            priority: dp.priority,
            project: dp.project,
            labels: dp.labels,
            due: dp.due,
            sub_issues: self.fx.display.show_sub_issues,
            updated: dp.updated,
            time_in_status: dp.time_in_status,
        };
        self.check_card_look(props, cx);
        let lists = self.board_lists(&scope);
        let frame = BoardFrame {
            props,
            key: scope.key.clone(),
            drag: drag::snapshot(cx),
            cursor: self.current_id().filter(|_| self.board_ui.kbd_cursor),
        };
        if self.lane_grouping().is_some() {
            let shown = lists
                .into_iter()
                .filter(|(col, ids)| !self.column_shut(&scope.key, *col, ids.len()))
                .collect();
            return self.render_swimlanes(shown, &frame, cx);
        }
        let t = theme(cx);
        let scroll = self.board_ui.scroll.clone();
        let mut cols = div()
            .id("board-cols")
            .size_full()
            .flex()
            .flex_row()
            .gap(px(COL_GAP))
            .px(px(3.))
            .pt(px(8.))
            .pb(px(ui::SCROLL_HINT_H))
            .overflow_x_scroll()
            // A vertical swipe belongs to the column under the pointer, never to the board.
            .restrict_scroll_to_axis()
            .track_scroll(&scroll);
        let mut shown = vec![];
        let mut hidden = vec![];
        for (ci, (col, ids)) in lists.into_iter().enumerate() {
            if self.column_shut(&scope.key, col, ids.len()) {
                hidden.push((ci, col, ids));
                continue;
            }
            shown.push((col, ids.clone()));
            cols = cols.child(if self.column_narrow(&scope.key, col) {
                self.render_narrow_column(ci, col, ids, &frame, cx)
            } else {
                self.render_column(ci, col, ids, &frame, cx)
            });
        }
        if !hidden.is_empty() {
            cols = cols.child(self.render_hidden_columns(hidden, &frame, cx));
        }
        let menu = shared::popover::leaving(
            self,
            cx,
            "board-column-menu",
            |t| t.board_ui.menu,
            |t, v| t.board_ui.menu = v,
            |t, cx| t.render_column_menu(&scope.key, cx),
        );
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .when(ui::probes_enabled(), |d| d.child(ui::probe("board".into())))
            .child(cols)
            .child(ui::scroll_hint_x(
                scroll.clone(),
                t.colors.canvas,
                t.colors.border_strong,
            ))
            .child(drag::auto_scroll(scroll, gpui::Axis::Horizontal, shown))
            .children(menu)
            .into_any_element()
    }
}
