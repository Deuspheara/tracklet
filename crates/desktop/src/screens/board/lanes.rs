//! Swimlanes: a board whose cards are also split into rows by the sub-grouping. Column titles
//! stand once at the top; each lane shows one cell per column, and a card dropped in a cell takes
//! the column's property and the lane's.
//!
//! Owns: `lane_grouping`, `lane_of`, `render_swimlanes`, `drop_in_lane`. Entry points:
//! `render_board` when a sub-grouping is chosen, `board_lists` (card order).
//! Depends on: `columns` (keys, names, property changes), `card`.
use super::columns::ColKey;
use super::props::{BoardFrame, CARD_GAP, CARD_W, COL_CARD_CAP, COL_GAP, COL_PAD, CardMarks};
use super::*;
use model::*;
use protocol::Op;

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
        let said = format!("{} moved", self.identifier_of(issue));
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
        let mut titles = div().flex().flex_none().gap(px(COL_GAP)).h(px(32.));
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
        let mut body = div().flex().flex_col().gap(px(8.)).child(titles);
        for (n, lane) in lanes.into_iter().enumerate() {
            let held: usize = lists
                .iter()
                .map(|(_, cards)| cards.iter().filter(|c| c.0 == lane).count())
                .sum();
            let name = lane.name(&self.lookup);
            let header = div()
                .id(("lane", n))
                .h(px(28.))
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
            for (ci, (col, cards)) in lists.iter().enumerate() {
                let col = *col;
                let here: Vec<(usize, Uuid)> = cards
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.0 == lane)
                    .map(|(at, c)| (at, c.1))
                    .collect();
                let more = here.len().saturating_sub(COL_CARD_CAP);
                let rendered: Vec<AnyElement> = here
                    .into_iter()
                    .take(COL_CARD_CAP)
                    .filter_map(|(at, id)| {
                        let data = self.sync.read(|c| self.board_card_data(c, id))?;
                        let marks = CardMarks {
                            cursor: frame.cursor == Some(id),
                            origin: Some((col, at)),
                        };
                        let probe = format!("card:{id}");
                        Some(self.render_card(data, frame.props, marks, probe, cx))
                    })
                    .collect();
                row = row.child(
                    div()
                        .id(("lane-cell", n * 1000 + ci))
                        .w(px(width))
                        .min_h(px(44.))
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
                        .children(rendered)
                        .children((more > 0).then(|| {
                            div()
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(format!("{more} more"))
                        })),
                );
            }
            body = body.child(header).child(row);
        }
        div()
            .id("board-lanes")
            .size_full()
            .overflow_scroll()
            .px(px(8.))
            .py(px(8.))
            .when(ui::probes_enabled(), |d| d.child(ui::probe("board".into())))
            .child(body)
            .with_scrollbar()
            .into_any_element()
    }
}
