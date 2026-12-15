//! Swimlanes: a board whose cards are also split into rows by the sub-grouping. Column titles
//! stand once at the top; each lane shows one cell per column, and a card dropped in a cell takes
//! the column's property and the lane's.
//!
//! Owns: `lane_grouping`, `lane_of`, `render_swimlanes`, `drop_in_lane`. Entry points:
//! `render_board` when a sub-grouping is chosen, `board_lists` (card order).
//! Depends on: `columns` (keys, names, property changes), `card`.
use super::columns::ColKey;
use super::drag::set_culled;
use super::props::{BoardFrame, CARD_GAP, CARD_W, COL_CARD_CAP, COL_GAP, COL_PAD, CardMarks};
use super::*;
use crate::i18n;
use crate::screens::shared::cull::{self, Item};
use model::*;
use protocol::Op;
use std::collections::HashMap;

/// Vertical measures of the swimlanes, shared by the layout and the culling.
const BODY_PAD: f32 = 8.;
const TITLES_H: f32 = 32.;
const LANE_GAP: f32 = 8.;
const LANE_HEAD_H: f32 = 28.;
const CELL_MIN_H: f32 = 44.;
/// About the height of a cell's "n more" line.
const MORE_H: f32 = 18.;

impl Tracklet {
    /// What the lanes stand for: the sub-grouping, unless it repeats the columns.
    pub(super) fn lane_grouping(&self) -> Option<Grouping> {
        let lanes = self.fx.display.sub_grouping;
        (lanes != Grouping::None && lanes != self.board_grouping() && !self.flat_list())
            .then_some(lanes)
    }

    pub(super) fn lane_of(&self, r: &Row) -> Option<GroupKey> {
        GroupKey::of(self.lane_grouping()?, r, &self.lookup)
    }

    /// The property a card takes on in lane `key` (`None`: lanes that dropping does not change).
    fn lane_change(&self, key: GroupKey, team: Uuid) -> Option<(&'static str, Value)> {
        match key {
            GroupKey::Status(_)
            | GroupKey::Label(_)
            | GroupKey::Parent(_)
            | GroupKey::Team(_)
            | GroupKey::Milestone(_) => None,
            GroupKey::Cycle(o) => Some(("cycle_id", o.map_or(Value::Null, Value::Id))),
            other => self.column_change(ColKey::Group(other), team),
        }
    }

    /// A card released in the cell of `col` and `lane`: both properties in one change.
    pub(crate) fn drop_in_lane(
        &mut self,
        issue: Uuid,
        col: ColKey,
        lane: GroupKey,
        cx: &mut Context<Self>,
    ) {
        let current = self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, issue)?;
            Some((r.clone(), self.lane_of(r)))
        });
        let Some((row, was)) = current else {
            return;
        };
        let Some(team) = row.id_field("team_id") else {
            return;
        };
        if let Some(why) = self.column_refusal(col, team) {
            self.toasts.push((why, web_time::Instant::now()));
            cx.notify();
            return;
        }
        let lane_move = (was != Some(lane))
            .then(|| self.lane_change(lane, team))
            .flatten();
        let fields: Fields = [self.column_change(col, team), lane_move]
            .into_iter()
            .flatten()
            .filter(|(field, value)| row.get(field) != Some(value))
            .map(|(field, value)| (field.to_string(), value))
            .collect();
        if fields.is_empty() {
            return;
        }
        let said = i18n::fill(
            i18n::t(i18n::MAC_APP_ISSUE_MOVED),
            "ident",
            self.identifier_of(issue),
        );
        let op = Op::Update {
            model: ModelKind::Issue,
            id: issue,
            fields,
        };
        ui::motion::flash([issue.as_u128()]);
        self.mutate_with_undo_toast(vec![op], said, cx);
    }

    /// The whole board as lanes, scrolling both ways.
    pub(super) fn render_swimlanes(
        &mut self,
        lists: Vec<(ColKey, Vec<Uuid>)>,
        frame: &BoardFrame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let width = CARD_W + 2. * COL_PAD;
        let lists: Vec<(ColKey, Vec<(GroupKey, Uuid)>)> = self.sync.read(|c| {
            lists
                .into_iter()
                .map(|(col, ids)| {
                    let cards = ids
                        .into_iter()
                        .filter_map(|id| {
                            let r = c.pool.get(ModelKind::Issue, id)?;
                            Some((self.lane_of(r)?, id))
                        })
                        .collect();
                    (col, cards)
                })
                .collect()
        });
        let mut lanes: Vec<GroupKey> = lists
            .iter()
            .flat_map(|(_, cards)| cards.iter().map(|c| c.0))
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        lanes.sort_by_cached_key(|k| (k.rank(&self.lookup), k.slug()));
        // Every column's cards by lane, with their place in the column.
        let mut cells: Vec<HashMap<GroupKey, Vec<(usize, Uuid)>>> = lists
            .iter()
            .map(|(_, cards)| {
                let mut by: HashMap<GroupKey, Vec<(usize, Uuid)>> = HashMap::new();
                for (at, (lane, id)) in cards.iter().enumerate() {
                    by.entry(*lane).or_default().push((at, *id));
                }
                by
            })
            .collect();
        // Only the cards the window can show are built. That needs every height: until all are
        // known, all are built (which measures them).
        let heights: HashMap<Uuid, f32> = cells
            .iter()
            .flat_map(|by| by.values().flat_map(|v| v.iter().take(COL_CARD_CAP)))
            .filter_map(|(_, id)| Some((*id, self.card_height(*id, cx)?)))
            .collect();
        let all_known = heights.len()
            == cells
                .iter()
                .flat_map(|by| by.values().map(|v| v.len().min(COL_CARD_CAP)))
                .sum::<usize>();
        let cell_height = |cell: Option<&Vec<(usize, Uuid)>>| {
            let cards = cell.map_or(&[][..], |v| v.as_slice());
            let shown = cards.len().min(COL_CARD_CAP);
            let mut h = cards
                .iter()
                .take(COL_CARD_CAP)
                .map(|(_, id)| heights.get(id).copied().unwrap_or_default() + CARD_GAP)
                .sum::<f32>();
            h += if cards.len() > shown {
                MORE_H
            } else if shown > 0 {
                -CARD_GAP
            } else {
                0.
            };
            (h + 2. * COL_PAD).max(CELL_MIN_H)
        };
        // Where each lane's cells start, and the height of the whole.
        let mut tops = Vec::with_capacity(lanes.len());
        let mut bottom = BODY_PAD + TITLES_H;
        for lane in &lanes {
            let top = bottom + 2. * LANE_GAP + LANE_HEAD_H;
            let tallest = cells
                .iter()
                .map(|by| cell_height(by.get(lane)))
                .fold(CELL_MIN_H, f32::max);
            tops.push(top);
            bottom = top + tallest;
        }
        let scroll = self.board_ui.lanes.clone();
        let window = cull::window_of(
            f32::from(scroll.offset().y),
            self.nav.win_h,
            bottom + BODY_PAD,
        );
        let mut titles = div().flex().flex_none().gap(px(COL_GAP)).h(px(TITLES_H));
        for (col, cards) in &lists {
            titles = titles.child(
                div()
                    .w(px(width))
                    .flex_none()
                    .px(px(COL_PAD))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(self.column_lead(*col, cx))
                    .child(self.column_name(*col))
                    .child(
                        div()
                            .text_color(t.colors.text_tertiary)
                            .child(cards.len().to_string()),
                    ),
            );
        }
        let mut body = div().flex().flex_col().gap(px(LANE_GAP)).child(titles);
        for (n, lane) in lanes.into_iter().enumerate() {
            let held: usize = cells
                .iter()
                .map(|by| by.get(&lane).map_or(0, Vec::len))
                .sum();
            let name = lane.name(&self.lookup);
            let header = div()
                .id(("lane", n))
                .h(px(LANE_HEAD_H))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .px(px(COL_PAD))
                .rounded(t.radii.md)
                .bg(t.colors.group_header)
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_secondary)
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("lane:{}", lane.slug())))
                })
                .child(name)
                .child(
                    div()
                        .text_color(t.colors.text_tertiary)
                        .child(held.to_string()),
                );
            let mut row = div().flex().flex_none().items_start().gap(px(COL_GAP));
            for (ci, (col, _)) in lists.iter().enumerate() {
                let col = *col;
                let here = cells[ci].remove(&lane).unwrap_or_default();
                let more = here.len().saturating_sub(COL_CARD_CAP);
                let mut y = tops[n] + COL_PAD;
                let mut rendered: Vec<Item> = Vec::new();
                for (at, id) in here.into_iter().take(COL_CARD_CAP) {
                    let h = heights.get(&id).copied().unwrap_or_default();
                    let top = y;
                    y += h + CARD_GAP;
                    if all_known && frame.cursor != Some(id) && !cull::shows(&window, top, h) {
                        set_culled(id, Some(top < window.start), cx);
                        rendered.push(Item::Skipped(h));
                        continue;
                    }
                    set_culled(id, None, cx);
                    let Some(data) = self.sync.read(|c| self.board_card_data(c, id)) else {
                        continue;
                    };
                    self.board_ui.measured.insert(id);
                    let marks = CardMarks {
                        cursor: frame.cursor == Some(id),
                        origin: Some((col, at)),
                    };
                    let probe = format!("card:{id}");
                    rendered.push(Item::Shown(self.render_card(
                        data,
                        frame.props,
                        marks,
                        probe,
                        cx,
                    )));
                }
                row = row.child(
                    div()
                        .id(("lane-cell", n * 1000 + ci))
                        .w(px(width))
                        .min_h(px(CELL_MIN_H))
                        .flex_none()
                        .p(px(COL_PAD))
                        .flex()
                        .flex_col()
                        .gap(px(CARD_GAP))
                        .rounded(t.radii.lg)
                        .drag_over::<DragIssue>({
                            let fill = t.colors.row_hover;
                            move |s, _, _, _| s.bg(fill)
                        })
                        .on_drop(cx.listener(move |this, d: &DragIssue, _, cx| {
                            this.drop_in_lane(d.0, col, lane, cx)
                        }))
                        .children(cull::spaced(rendered, CARD_GAP))
                        .children((more > 0).then(|| {
                            div()
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(i18n::fill(
                                    i18n::t(i18n::MAC_LISTS_COUNT_MORE),
                                    "count",
                                    more,
                                ))
                        })),
                );
            }
            body = body.child(header).child(row);
        }
        div()
            .id("board-lanes")
            .size_full()
            .overflow_scroll()
            .track_scroll(&scroll)
            .px(px(BODY_PAD))
            .py(px(BODY_PAD))
            .when(ui::probes_enabled(), |d| d.child(ui::probe("board".into())))
            .child(body)
            .with_scrollbar_for(&scroll)
            .into_any_element()
    }
}
