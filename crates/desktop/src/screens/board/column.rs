//! One board column: header (glyph, title, live count, `...` menu, add button), drop zone with the
//! drag placeholder, and its capped card list.
//!
//! Owns: `render_column`, `column_drop_target`.
//! Entry points: called from `render_board`.
//! Depends on: `card`, `drag`, `slot`, `props`, `empty_states::column_empty`.
use super::columns::ColKey;
use super::drag::{auto_scroll, set_culled, track_column};
use super::props::{BoardFrame, CARD_GAP, CARD_W, COL_CARD_CAP, COL_PAD, CardMarks};
use super::*;
use crate::i18n;
use crate::screens::shared::cull::{self, Item};
use gpui::{Div, Stateful};

/// Padding above the first card of a column, and the height of its "n more" line.
pub(super) const CARDS_TOP: f32 = 9.;
const MORE_H: f32 = 28.;

impl Tracklet {
    /// Make `el` accept cards for column `col` holding `ids`: tracks the drop slot and drops.
    /// `listed`: the cards are on screen, so the pointer chooses the position; a collapsed or
    /// hidden column takes them at its end.
    pub(super) fn column_drop_target(
        &self,
        el: Stateful<Div>,
        col: ColKey,
        ids: &[Uuid],
        listed: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (moving, dropping) = (ids.to_vec(), ids.to_vec());
        el.on_drag_move::<DragIssue>(cx.listener(
            move |_, e: &gpui::DragMoveEvent<DragIssue>, window, cx| {
                cx.set_active_drag_cursor_style(gpui::CursorStyle::ClosedHand, window);
                if track_column(col, &moving, e.bounds, e.event.position, cx) {
                    cx.notify();
                }
            },
        ))
        .on_drop(cx.listener(move |this, d: &DragIssue, window, cx| {
            this.drop_dragged(d.0, col, &dropping, listed, window, cx)
        }))
    }

    /// Column `ci`: header, cards (capped) and the drop target.
    pub(super) fn render_column(
        &mut self,
        ci: usize,
        col: ColKey,
        ids: Vec<Uuid>,
        frame: &BoardFrame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let props = frame.props;
        let drag = frame.drag;
        let scroll = self
            .board_ui
            .columns
            .entry(col.scroll_id())
            .or_default()
            .clone();
        // The dragged card leaves the list; its placeholder takes the slot.
        let listed: Vec<Uuid> = ids
            .iter()
            .copied()
            .filter(|i| drag.is_none_or(|d| d.issue != *i))
            .collect();
        let slot_at = drag.and_then(|d| d.slot).filter(|s| s.0 == col);
        let shown_n = listed.len() + usize::from(slot_at.is_some());
        let hot = drag.is_some_and(|d| d.over == Some(col));
        let more = listed.len().saturating_sub(COL_CARD_CAP);
        let bottom = if self.multi.is_empty() {
            COL_PAD
        } else {
            BULK_CLEARANCE
        };
        // Only the cards the window can show are built. That needs every height: until all are
        // known, all are built (which measures them).
        let heights: Vec<Option<f32>> = listed
            .iter()
            .take(COL_CARD_CAP)
            .map(|id| self.card_height(*id, cx))
            .collect();
        let all_known = heights.iter().all(Option::is_some);
        let content: f32 = heights.iter().flatten().map(|h| h + CARD_GAP).sum::<f32>()
            + CARDS_TOP
            + bottom
            + if more > 0 { MORE_H } else { 0. };
        let window = cull::window_of(f32::from(scroll.offset().y), self.nav.win_h, content);
        let dragged_at = drag.and_then(|d| ids.iter().position(|x| *x == d.issue));
        let mut y = CARDS_TOP;
        let mut cards: Vec<Item> = Vec::with_capacity(heights.len());
        for (k, (id, height)) in listed.iter().zip(heights).enumerate() {
            let h = height.unwrap_or_default();
            let at = y;
            y += h + CARD_GAP;
            if all_known && frame.cursor != Some(*id) && !cull::shows(&window, at, h) {
                set_culled(*id, Some(at < window.start), cx);
                cards.push(Item::Skipped(h));
                continue;
            }
            set_culled(*id, None, cx);
            let Some((data, key)) = self.sync.read(|c| {
                let key = c
                    .pool
                    .get(ModelKind::Issue, *id)?
                    .str("sort_key")
                    .to_string();
                Some((self.board_card_data(c, *id)?, key))
            }) else {
                continue;
            };
            self.exits.remember_card(key, &data);
            self.board_ui.measured.insert(*id);
            let origin = k + usize::from(dragged_at.is_some_and(|d| k >= d));
            let marks = CardMarks {
                cursor: frame.cursor == Some(*id),
                origin: Some((col, origin)),
            };
            let probe = format!("card-{ci}-{k}");
            cards.push(Item::Shown(self.render_card(data, props, marks, probe, cx)));
        }
        // Deleted / archived cards fade where they were.
        if let ColKey::State(sid) = col {
            let mut leaving = self.board_exits(sid, props, cx);
            leaving.sort_by(|a, b| a.0.cmp(&b.0));
            let keys: Vec<String> = self.sync.read(|c| {
                listed
                    .iter()
                    .filter(|_| !leaving.is_empty())
                    .filter_map(|i| c.pool.get(ModelKind::Issue, *i))
                    .map(|r| r.str("sort_key").to_string())
                    .collect()
            });
            for (offset, (key, card)) in leaving.into_iter().enumerate() {
                let at = keys.iter().take_while(|k| **k < key).count() + offset;
                cards.insert(at.min(cards.len()), Item::Shown(card));
            }
        }
        if let Some(d) = drag {
            // Insert from the back so the earlier index stays true.
            let mut extra: Vec<(usize, AnyElement)> = vec![];
            if let Some((_, at)) = slot_at {
                extra.push((at, slot::placeholder(d.height, d.generation, cx)));
            }
            if let Some((c, at)) = d.previous
                && c == col
                && let Some(gap) = slot::closing_gap(d.height, d.generation)
            {
                // Positions after the new placeholder shift by one.
                let shift = usize::from(slot_at.is_some_and(|s| s.1 < at));
                extra.push((at + shift, gap));
            }
            extra.sort_by_key(|x| x.0);
            for (at, el) in extra {
                cards.insert(at.min(cards.len()), Item::Shown(el));
            }
        }
        let empty_zone = cards.is_empty();
        let slug = col.slug();
        let add = self.header_button(
            ("column-add", ci),
            "plus",
            i18n::t(i18n::MAC_LISTS_ADD_ISSUE),
            format!("col-add-{ci}"),
            cx,
        );
        let more_button = self.header_button(
            ("column-more", ci),
            "ellipsis",
            i18n::t(i18n::MAC_LISTS_COLUMN_ACTIONS),
            format!("col-more-{ci}"),
            cx,
        );
        let column = div()
            .id(("column", ci))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("col-{ci}")))
            })
            .w(px(CARD_W + COL_PAD * 2.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .rounded(t.radii.lg)
            .bg(if hot {
                t.colors.accent_soft
            } else {
                t.colors.window.opacity(0.5)
            })
            .border_1()
            .border_color(if hot {
                t.colors.accent.opacity(0.4)
            } else {
                gpui::transparent_black()
            })
            .child(
                div()
                    .h(px(metrics::GROUP_H))
                    .flex_none()
                    .px(px(COL_PAD))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.column_lead(col, cx))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(self.column_name(col)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(t.text.body)
                            .text_color(if hot {
                                t.colors.text
                            } else {
                                t.colors.text_tertiary
                            })
                            .child(shown_n.to_string()),
                    )
                    .child(div().flex_1())
                    .child(
                        more_button
                            .child(ui::trigger_bounds(menu::trigger_key(&slug)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.board_ui.menu = Some(col);
                                cx.notify();
                            })),
                    )
                    .child(
                        add.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.create_in_column(col, window, cx)
                        })),
                    ),
            )
            .child(
                div()
                    .id(("column-cards", ci))
                    .flex_1()
                    .min_h_0()
                    .px(px(COL_PAD))
                    .pt(px(CARDS_TOP))
                    .pb(px(bottom))
                    .flex()
                    .flex_col()
                    .gap(px(CARD_GAP))
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&scroll)
                    .children(cull::spaced(cards, CARD_GAP))
                    .when(empty_zone, |d| {
                        d.child(empty_states::column_empty(drag.is_some(), cx))
                    })
                    .when(more > 0, |d| {
                        d.child(
                            div()
                                .h(px(MORE_H))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(i18n::fill(
                                    i18n::t(i18n::MAC_LISTS_COUNT_MORE),
                                    "count",
                                    more,
                                )),
                        )
                    })
                    .with_scrollbar_for(&scroll),
            )
            .child(auto_scroll(scroll, gpui::Axis::Vertical, vec![]));
        self.column_drop_target(column, col, &ids, true, cx)
            .into_any_element()
    }

    /// A 24 px icon button of a column header.
    fn header_button(
        &self,
        id: (&'static str, usize),
        glyph: &'static str,
        name: &'static str,
        probe: String,
        cx: &App,
    ) -> Stateful<Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(name)
            .when(ui::probes_enabled(), |d| d.child(ui::probe(probe)))
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.row_hover, t.radii.pill)
            .child(icon(glyph, 16., t.colors.text_tertiary))
    }

    /// The `+` of a column: the create dialog preset to the column's value.
    fn create_in_column(&mut self, col: ColKey, window: &mut Window, cx: &mut Context<Self>) {
        match col {
            ColKey::State(s) => {
                // In the team one is working in, if the board holds it and it has this status;
                // else in the team the status belongs to.
                let held = self.board_scope().map_or_else(Vec::new, |b| b.teams);
                let near = self
                    .current_team()
                    .filter(|t| held.contains(t))
                    .and_then(|t| Some((t, self.state_for(s, t)?)));
                let own = self.lookup.states.get(&s).map(|x| (x.team, s));
                let Some((team, state)) = near.or(own) else {
                    return;
                };
                self.open_create_in_state(Some(state), window, cx);
                if let Some(c) = &mut self.create {
                    c.team = team;
                }
            }
            ColKey::Group(g) => {
                self.open_create(None, window, cx);
                if let Some(c) = &mut self.create {
                    match g {
                        GroupKey::Priority(p) => c.priority = p,
                        GroupKey::Assignee(a) => c.assignee = a,
                        GroupKey::Project(p) => c.project = p,
                        _ => {}
                    }
                }
            }
        }
    }
}
