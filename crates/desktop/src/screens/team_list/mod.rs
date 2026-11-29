//! Team issue list screen: the virtualised list, collapsible group headers, issue rows, selection,
//! row dragging and the list header.
//!
//! Owns: `render_team_list` (also used by my-issues, cycle and project screens), `KBD_NAV`;
//! children: `state` (`ListUi`), `actions` (folding, cursor, `list::*` keys), `select`, `fold`,
//! `row_drag`, `group_header`, `issue_row`, `header`, `capture`.
//! Entry points: `render_team_list`, `render_list_header`, `render_issue_row`.
//! Depends on: `filters` (filter bar and hidden footer), `empty_states` (list empties).
//! Not allowed: mutating state while rendering beyond keeping the cursor on a visible row (actions
//! live on `Tracklet`).
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

mod actions;
mod capture;
mod fold;
mod group_header;
mod header;
mod issue_row;
mod row_drag;
mod select;
mod state;

pub use state::ListUi;

/// The keyboard cursor's marker: an accent bar at the left edge of a row or header.
pub(super) fn cursor_bar(color: Hsla) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(px(2.))
        .bg(color)
}

/// True once the user navigated with the keyboard: only then the cursor row is highlighted
/// (no stale cursor on first paint, mouse input clears it).
pub(crate) static KBD_NAV: AtomicBool = AtomicBool::new(false);

impl Tracklet {
    /// The list body (or the matching empty state when there are no items).
    pub(crate) fn render_team_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.items.is_empty() {
            return self.render_list_empty(cx);
        }
        self.normalize_list_cursor();
        let this = cx.entity();
        let footer = self.render_hidden_footer(cx);
        // The bulk bar must not cover the last rows: the list can scroll past it.
        let under = if self.multi.is_empty() {
            0.
        } else {
            BULK_CLEARANCE
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            // A real pointer move (>= 2px) returns to pointer modality; scrolling under a still
            // cursor sends no move events, so it never triggers hover.
            .on_mouse_move(cx.listener(|_, ev: &gpui::MouseMoveEvent, _, cx| {
                static LAST: std::sync::Mutex<(f32, f32)> = std::sync::Mutex::new((0., 0.));
                let (x, y) = (f32::from(ev.position.x), f32::from(ev.position.y));
                let mut l = LAST.lock().unwrap();
                let moved = (x - l.0).abs().max((y - l.1).abs()) >= 2.;
                if moved {
                    *l = (x, y);
                    if KBD_NAV.swap(false, Ordering::Relaxed) {
                        cx.notify();
                    }
                }
            }))
            .child(ui::scrollbar_over(
                "team-list-bar",
                gpui::list(self.list_state.clone(), move |i, w, cx| {
                    // Tabbing onto the list shows where its cursor is.
                    let tabbed = this.read(cx).focus.is_focused(w) && ui::modality::is_keyboard();
                    let focused = tabbed || KBD_NAV.load(Ordering::Relaxed);
                    this.update(cx, |this, cx| this.render_list_item(i, focused, tabbed, cx))
                })
                .w_full()
                .flex_1()
                .pb(px(under)),
                &self.list_state,
            ))
            .children(footer)
            .into_any_element()
    }

    /// One virtualized list item (group header or issue row), built on demand. `focused`: draw the
    /// keyboard cursor; `ring`: the list has keyboard focus.
    pub(crate) fn render_list_item(
        &mut self,
        i: usize,
        focused: bool,
        ring: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let cur = self.current_id();
        let Some(it) = self.items.get(i).cloned() else {
            return div().into_any_element();
        };
        match it {
            Item::Header { kind, count } => {
                let key = GroupKey::Status(kind);
                let cursor = focused && self.header_cursor() == Some(key);
                self.render_status_header(i, kind, count, cursor, cx)
            }
            Item::Group { key, count } => {
                let cursor = focused && self.header_cursor() == Some(key);
                self.render_group_header(i, key, count, cursor, cx)
            }
            Item::Sub { key, count } => self.render_sub_header(i, key, count, cx),
            Item::Leaving(id) => self.render_exit_item(i, id, cx),
            Item::Issue(id) => {
                let rd = self.sync.read(|c| self.row_data(c, id));
                let Some(rd) = rd else {
                    return div().h(t.row_height).into_any_element();
                };
                self.exits.remember_row(&rd);
                let cursor = Some(id) == cur;
                let selected = cursor && (focused || self.detail.is_some());
                let checked = self.multi.contains(&id);
                let row = self.render_issue_row(i, rd, selected, checked, cx);
                let row = if ring && cursor {
                    // The focus marker: an accent bar at the cursor row's left edge.
                    div()
                        .relative()
                        .child(row)
                        .child(
                            cursor_bar(t.colors.border_focus).when(ui::probes_enabled(), |d| {
                                d.child(ui::probe("list-focus".into()))
                            }),
                        )
                        .into_any_element()
                } else {
                    row
                };
                let ui_ = &self.list_ui;
                let closing = ui_.closing.contains(&id);
                if closing || ui_.opening.contains(&id) {
                    fold::folding_row(row, closing, ui_.generation, id, t.row_height)
                } else {
                    row
                }
            }
        }
    }
}
