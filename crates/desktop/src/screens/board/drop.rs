//! Putting a card somewhere: a mouse drop or a keyboard move changes the column's property and the
//! sort key in one undoable step, then the card settles into its slot.
//!
//! Owns: `drop_dragged`, `place_card`.
//! Entry points: column drop targets, `actions::move_card`.
//! Depends on: `app::actions::order::place_issues`, `drag`, `slot`.
use super::columns::ColKey;
use super::drag::BoardDrag;
use super::state::Settle;
use super::*;
use crate::app::Placement;
use crate::i18n;
use web_time::Instant;

/// Movement below this is a click whose pointer slipped, not a drag.
const SLIP_PX: f32 = 5.;
/// Bounds key of the drop placeholder.
pub(super) const SLOT_KEY: &str = "board-slot";

impl Tracklet {
    /// A card was released on column `col` (`ids`: its cards; `listed`: they are on screen). A
    /// drop that barely moved opens the card, as the click it was meant to be.
    pub(super) fn drop_dragged(
        &mut self,
        issue: Uuid,
        col: ColKey,
        ids: &[Uuid],
        listed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = window.mouse_position();
        let slot = ui::bounds_of(cx, SLOT_KEY);
        let g = cx.default_global::<BoardDrag>();
        let over = g.over.take().filter(|o| listed && o.0 == col);
        let (start, grab) = (g.start, g.grab);
        let moved = f32::from((at.x - start.x).abs().max((at.y - start.y).abs()));
        if g.dragging == Some(issue) && moved < SLIP_PX {
            if let Some(ix) = self.query.ids().iter().position(|x| *x == issue) {
                self.cursor = ix;
            }
            if !self.click_select(issue, window.modifiers(), cx) {
                self.open_detail(issue, window, cx);
            }
            return;
        }
        let others = ids.iter().filter(|i| **i != issue).count();
        let index = over.map_or(others, |o| o.1);
        self.place_card(issue, col, index, false, cx);
        if let Some(slot) = slot.filter(|_| over.is_some() && self.exits.animates()) {
            self.start_settle(issue, at - grab - slot.origin, cx);
        }
    }

    /// Move `issue` to position `index` of column `col` (counted without the card itself).
    /// `announce`: say where it went, with Undo, when it changed column.
    pub(crate) fn place_card(
        &mut self,
        issue: Uuid,
        col: ColKey,
        index: usize,
        announce: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(scope) = self.board_scope() else {
            return;
        };
        let lists = self.board_lists(&scope);
        let from = lists
            .iter()
            .find_map(|(c, v)| v.iter().position(|x| *x == issue).map(|i| (*c, i)));
        if from == Some((col, index)) {
            return;
        }
        let others: Vec<Uuid> = lists
            .into_iter()
            .find(|(c, _)| *c == col)
            .map(|(_, v)| v.into_iter().filter(|x| *x != issue).collect())
            .unwrap_or_default();
        let crossing = from.is_none_or(|f| f.0 != col);
        let team = self.team_of_issue(issue);
        if let Some(why) = team
            .filter(|_| crossing)
            .and_then(|t| self.column_refusal(col, t))
        {
            self.toasts.push((why, Instant::now()));
            cx.notify();
            return;
        }
        let change = team
            .filter(|_| crossing)
            .and_then(|t| self.column_change(col, t));
        let toast = (announce && crossing).then(|| {
            let said = i18n::fill(
                i18n::t(i18n::MAC_APP_ISSUE_MOVED_TO),
                "ident",
                self.identifier_of(issue),
            );
            i18n::fill(&said, "name", self.column_name(col))
        });
        ui::motion::flash([issue.as_u128()]);
        self.place_issues(
            vec![Placement { issue, change }],
            Some((others, index)),
            toast,
            cx,
        );
        if let Some(ix) = self.query.ids().iter().position(|x| *x == issue) {
            self.cursor = ix;
        }
        cx.notify();
    }

    pub(super) fn team_of_issue(&self, issue: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.id_field("team_id"))
        })
    }

    fn start_settle(
        &mut self,
        issue: Uuid,
        offset: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.board_ui.generation += 1;
        let generation = self.board_ui.generation;
        self.board_ui.settle = Some(Settle {
            issue,
            offset,
            generation,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(ui::motion::BASE + ui::motion::EXIT_SLACK)
                .await;
            this.update(cx, |t, cx| {
                if t.board_ui
                    .settle
                    .is_some_and(|s| s.generation == generation)
                {
                    t.board_ui.settle = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
