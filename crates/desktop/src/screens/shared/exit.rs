//! Deleted / archived rows leaving a list: a snapshot of the row stays where it was while it fades
//! (and, in lists, closes its slot), then goes away.
//!
//! Owns: `ExitState`, `RowExit`, `Tracklet::{begin_row_exit, begin_remote_exits, splice_row_exits,
//! board_exits, render_exit_item}`.
//! Entry points: `begin_row_exit` BEFORE a local mutation that removes rows; `begin_remote_exits`
//! with the pool changes, before the lists are rebuilt (removals by someone else);
//! `splice_row_exits` at the end of every `rebuild_items`. Rendering calls `ExitState::remember_*`
//! so a row deleted remotely (already gone from the pool) can still be drawn leaving.
//! Invariants: nothing happens with reduced motion or for more than `EXIT_CAP` rows at once (bulk
//! removals are instant); a row that is visible again (undo) drops its snapshot; with no exit
//! running the cost to a list rebuild is one `is_empty` check.
//! Depends on: `row_data`, `board` (card snapshot), `ui::motion::collapse_out`.
use super::*;
use crate::screens::CardData;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use sync_client::{Change, ChangeKind};

/// Most rows animated at once.
pub(crate) const EXIT_CAP: usize = 40;

/// How long a snapshot is kept.
pub(crate) fn exit_hold() -> Duration {
    ui::motion::BASE + ui::motion::EXIT_SLACK
}

/// One issue row on its way out.
#[derive(Clone)]
pub(crate) struct RowExit {
    pub id: Uuid,
    /// Distinguishes two exits of the same issue (animation id and expiry).
    pub generation: u64,
    view: View,
    /// Item index the row had.
    at: usize,
    row: RowData,
    /// Board only: (state column, sort key, card).
    card: Option<(Uuid, String, CardData)>,
}

/// Most remembered rows before the memory starts over (far more than a screen shows).
const SEEN_CAP: usize = 512;

/// A row as last drawn.
#[derive(Clone, Default)]
struct Seen {
    row: Option<RowData>,
    /// Board only: (sort key, card).
    card: Option<(String, CardData)>,
}

/// Rows currently leaving.
#[derive(Default)]
pub struct ExitState {
    rows: Vec<RowExit>,
    generation: u64,
    /// Last drawn rows and cards, for removals that arrive from the server.
    seen: HashMap<Uuid, Seen>,
    /// Overrides the system "reduce motion" setting (tests).
    pub(crate) reduced: Option<bool>,
}

impl ExitState {
    /// Whether removals animate.
    pub(crate) fn animates(&self) -> bool {
        !self.reduced.unwrap_or_else(ui::motion::reduce_motion)
    }

    fn slot(&mut self, id: Uuid) -> &mut Seen {
        if self.seen.len() >= SEEN_CAP && !self.seen.contains_key(&id) {
            self.seen.clear();
        }
        self.seen.entry(id).or_default()
    }

    /// Keep how a list row was just drawn.
    pub(crate) fn remember_row(&mut self, row: &RowData) {
        if self.animates() {
            self.slot(row.id).row = Some(row.clone());
        }
    }

    /// Keep how a board card was just drawn.
    pub(crate) fn remember_card(&mut self, sort_key: String, card: &CardData) {
        if self.animates() {
            let id = card.rd.id;
            self.slot(id).card = Some((sort_key, card.clone()));
        }
    }

    /// A fresh animation generation.
    pub(crate) fn next_generation(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }
}

impl Tracklet {
    /// Remember how the rows of `ids` look, so they can leave instead of vanishing. Call before
    /// the mutation; a view without these rows records nothing.
    pub(crate) fn begin_row_exit(&mut self, ids: &[Uuid], cx: &mut Context<Self>) {
        if !self.exits.animates() || ids.is_empty() || ids.len() > EXIT_CAP {
            return;
        }
        let wanted: HashSet<Uuid> = ids.iter().copied().collect();
        // Positions as if no earlier exit were in the list.
        let found: Vec<(usize, Uuid)> = self
            .items
            .iter()
            .filter(|i| !matches!(i, Item::Leaving(_)))
            .enumerate()
            .filter_map(|(at, i)| match i {
                Item::Issue(id) if wanted.contains(id) => Some((at, *id)),
                _ => None,
            })
            .collect();
        if found.is_empty() {
            return;
        }
        let generation = self.exits.next_generation();
        let board = self.showing_board();
        let new: Vec<RowExit> = self.sync.read(|c| {
            found
                .iter()
                .filter_map(|(at, id)| {
                    // A row deleted remotely is gone from the pool: use the last drawing.
                    let seen = self.exits.seen.get(id);
                    let card = board
                        .then(|| {
                            let live = c.pool.get(ModelKind::Issue, *id).and_then(|r| {
                                let card = self.board_card_data(c, *id)?;
                                Some((r.str("sort_key").to_string(), card))
                            });
                            let (key, card) = live.or_else(|| seen?.card.clone())?;
                            Some((card.state, key, card))
                        })
                        .flatten();
                    let row = self
                        .row_data(c, *id)
                        .or_else(|| seen?.row.clone())
                        .or_else(|| card.as_ref().map(|c| c.2.rd.clone()))?;
                    Some(RowExit {
                        id: *id,
                        generation,
                        view: self.view.clone(),
                        at: *at,
                        row,
                        card,
                    })
                })
                .collect()
        });
        self.exits.rows.retain(|r| !wanted.contains(&r.id));
        self.exits.rows.extend(new);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(exit_hold()).await;
            this.update(cx, |t, cx| t.finish_row_exit(generation, cx))
                .ok();
        })
        .detach();
    }

    /// Issues deleted or archived by someone else (or by any path that did not call
    /// `begin_row_exit`) leave like local ones. Call before the lists are rebuilt.
    pub(crate) fn begin_remote_exits(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        let gone: Vec<Uuid> = self.sync.read(|c| {
            changes
                .iter()
                .filter(|ch| ch.model == ModelKind::Issue)
                .filter(|ch| {
                    ch.kind == ChangeKind::Removed
                        || c.pool
                            .get(ModelKind::Issue, ch.id)
                            .is_some_and(|r| r.get("archived_at").is_some_and(|v| !v.is_null()))
                })
                .map(|ch| ch.id)
                .filter(|id| !self.exits.rows.iter().any(|r| r.id == *id))
                .collect()
        });
        self.begin_row_exit(&gone, cx);
    }

    fn finish_row_exit(&mut self, generation: u64, cx: &mut Context<Self>) {
        let before = self.exits.rows.len();
        self.exits.rows.retain(|r| r.generation != generation);
        if self.exits.rows.len() != before {
            self.rebuild_items();
            cx.notify();
        }
    }

    /// Put the leaving rows back at their old positions in the freshly built item list.
    pub(crate) fn splice_row_exits(&mut self) {
        if self.exits.rows.is_empty() {
            return;
        }
        let present: HashSet<Uuid> = self.query.ids().iter().copied().collect();
        let view = self.view.clone();
        self.exits
            .rows
            .retain(|r| r.view == view && !present.contains(&r.id));
        let mut leaving: Vec<(usize, Uuid)> =
            self.exits.rows.iter().map(|r| (r.at, r.id)).collect();
        leaving.sort_unstable_by_key(|x| x.0);
        for (at, id) in leaving {
            let at = at.min(self.items.len());
            self.items.insert(at, Item::Leaving(id));
            for p in &mut self.issue_pos {
                if *p >= at {
                    *p += 1;
                }
            }
        }
    }

    /// The list item of a leaving row: inert, fading, its slot closing.
    pub(crate) fn render_exit_item(
        &mut self,
        item_ix: usize,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let height = theme(cx).row_height;
        let Some(exit) = self.exits.rows.iter().find(|r| r.id == id).cloned() else {
            return div().into_any_element();
        };
        let row = self.render_issue_row(item_ix, exit.row, false, false, cx);
        ui::motion::collapse_out(
            inert(row, "row-exit", exit.generation, id),
            ("row-exit-anim", exit_key(exit.generation, id)),
            height,
        )
    }

    /// Cards leaving the column of state `state`: `(sort key, faded card)`.
    pub(crate) fn board_exits(
        &mut self,
        state: Uuid,
        props: crate::screens::CardProps,
        cx: &mut Context<Self>,
    ) -> Vec<(String, AnyElement)> {
        if self.exits.rows.is_empty() {
            return vec![];
        }
        let leaving: Vec<(u64, Uuid, String, CardData)> = self
            .exits
            .rows
            .iter()
            .filter(|r| r.view == self.view)
            .filter_map(|r| {
                let (s, key, card) = r.card.clone()?;
                (s == state).then_some((r.generation, r.id, key, card))
            })
            .collect();
        leaving
            .into_iter()
            .map(|(generation, id, key, card)| {
                let probe = format!("card-exit-{id}");
                let card = self.render_card(card, props, Default::default(), probe, cx);
                let faded = ui::motion::fade_out(
                    div()
                        .flex_none()
                        .child(inert(card, "card-exit", generation, id)),
                    ("card-exit-anim", exit_key(generation, id)),
                    ui::motion::EXIT_BASE,
                );
                (key, faded)
            })
            .collect()
    }
}

fn exit_key(generation: u64, id: Uuid) -> usize {
    (id.as_u128() as u64 ^ generation.rotate_left(32)) as usize
}

/// Cover `el` so the snapshot cannot be hovered, clicked or dragged.
pub(crate) fn inert(el: AnyElement, tag: &'static str, generation: u64, id: Uuid) -> AnyElement {
    div()
        .id((tag, exit_key(generation, id)))
        .relative()
        .child(el)
        .child(div().absolute().top_0().left_0().size_full().occlude())
        .into_any_element()
}
