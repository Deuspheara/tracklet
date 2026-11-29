//! Dragging list rows: onto another group changes that property; between rows, with manual
//! ordering, it also sets the order.
//!
//! Owns: the `ListDrag` global, `accepts_group`, `accepts_row`, `drop_slipped`,
//! `drop_on_group`, `drop_on_row`.
//! Entry points: rows and headers (drag sources and drop targets).
//! Depends on: `app::actions::order::place_issues`.
use super::*;
use crate::app::Placement;
use gpui::{Pixels, Point};

/// Movement below this is a click whose pointer slipped, not a drag.
const SLIP_PX: f32 = 5.;

/// The row drag in flight (valid only while gpui reports an active drag).
#[derive(Default)]
pub(super) struct ListDrag {
    /// The row under the pointer at pick-up.
    pub grabbed: Uuid,
    /// Everything being moved.
    pub ids: Vec<Uuid>,
    /// Group the grabbed row was in.
    pub group: Option<GroupKey>,
    pub manual: bool,
    pub start: Point<Pixels>,
}
impl gpui::Global for ListDrag {}

/// Whether a drop on the header of `key` would do anything.
pub(super) fn accepts_group(key: GroupKey, cx: &mut App) -> bool {
    !matches!(key, GroupKey::Label(_)) && cx.default_global::<ListDrag>().group != Some(key)
}

/// Whether the drag in flight picked up row `id`.
pub(super) fn grabbed(id: Uuid, cx: &mut App) -> bool {
    cx.default_global::<ListDrag>().grabbed == id
}

/// Whether a drop on row `id` of group `key` would do anything.
pub(super) fn accepts_row(id: Uuid, key: Option<GroupKey>, cx: &mut App) -> bool {
    let d = cx.default_global::<ListDrag>();
    if d.ids.contains(&id) {
        return false;
    }
    match key {
        Some(k) if d.group != Some(k) => !matches!(k, GroupKey::Label(_)),
        _ => d.manual,
    }
}

impl Tracklet {
    /// Group of the issue under the current grouping.
    pub(crate) fn group_of(&self, id: Uuid) -> Option<GroupKey> {
        let g = self.list_grouping();
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .and_then(|r| GroupKey::of(g, r, &self.lookup))
        })
    }

    /// The field change that puts `issue` into group `key` (`like`: a row already in it, whose
    /// exact status wins over the first status of its kind).
    fn group_change(
        &self,
        issue: Uuid,
        key: GroupKey,
        like: Option<Uuid>,
    ) -> Option<(&'static str, Value)> {
        let id = |o: Option<Uuid>| o.map_or(Value::Null, Value::Id);
        Some(match key {
            GroupKey::Status(kind) => {
                let team = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Issue, issue)
                        .and_then(|r| r.id_field("team_id"))
                })?;
                let of_team = |s: &Uuid| {
                    self.lookup
                        .states_by_team
                        .get(&team)
                        .is_some_and(|v| v.contains(s))
                };
                let state = like
                    .and_then(|l| self.state_of_issue(l))
                    .filter(of_team)
                    .or_else(|| {
                        self.lookup
                            .states_by_team
                            .get(&team)?
                            .iter()
                            .copied()
                            .find(|s| self.lookup.states.get(s).is_some_and(|x| x.kind == kind))
                    })?;
                ("state_id", Value::Id(state))
            }
            GroupKey::Priority(p) => ("priority", Value::Int(p)),
            GroupKey::Assignee(o) => ("assignee_id", id(o)),
            GroupKey::Project(o) => ("project_id", id(o)),
            GroupKey::Cycle(o) => ("cycle_id", id(o)),
            // Dropping cannot say which label, parent, team or milestone move is meant safely.
            GroupKey::Label(_)
            | GroupKey::Parent(_)
            | GroupKey::Team(_)
            | GroupKey::Milestone(_) => return None,
        })
    }

    /// The payload of a drag starting on row `id`: the whole selection when it is part of it.
    pub(super) fn drag_ids(&self, id: Uuid) -> Vec<Uuid> {
        if self.multi.contains(&id) {
            let order = self.selection_order();
            order
                .into_iter()
                .filter(|i| self.multi.contains(i))
                .collect()
        } else {
            vec![id]
        }
    }

    /// A drop on the grabbed row that barely moved was meant as a click: do what the click does.
    /// True when `id` is the grabbed row (nothing is moved then, slipped or not).
    pub(super) fn drop_slipped(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let at = window.mouse_position();
        let d = cx.default_global::<ListDrag>();
        if d.grabbed != id {
            return false;
        }
        let moved = f32::from((at.x - d.start.x).abs().max((at.y - d.start.y).abs()));
        if moved < SLIP_PX {
            if let Some(ix) = self.query.ids().iter().position(|x| *x == id) {
                self.cursor = ix;
                self.list_ui.header = None;
            }
            window.focus(&self.focus, cx);
            if !self.click_select(id, window.modifiers(), cx) && self.detail.is_some() {
                self.open_detail(id, window, cx);
            }
        }
        true
    }

    /// Rows dropped on the header of `key`: they join that group (at its end in manual order).
    pub(super) fn drop_on_group(&mut self, id: Uuid, key: GroupKey, cx: &mut Context<Self>) {
        let ids = self.drag_ids(id);
        self.place_in_list(&ids, Some(key), None, cx);
    }

    /// Rows dropped on row `target`: they join its group, and in manual order go before it.
    pub(super) fn drop_on_row(&mut self, id: Uuid, target: Uuid, cx: &mut Context<Self>) {
        let ids = self.drag_ids(id);
        if ids.contains(&target) {
            return;
        }
        let key = self.group_of(target);
        self.place_in_list(&ids, key, Some(target), cx);
    }

    fn place_in_list(
        &mut self,
        ids: &[Uuid],
        key: Option<GroupKey>,
        before: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let manual = self.fx.display.ordering == OrderBy::Manual;
        // Status groups sort by exact status first, so the order lives within one status.
        let by_status = self.list_grouping() == Grouping::Status;
        let to_state = by_status
            .then(|| match before {
                Some(b) => self.state_of_issue(b),
                None => key
                    .zip(ids.first())
                    .and_then(|(k, id)| self.group_change(*id, k, None))
                    .and_then(|c| c.1.as_id()),
            })
            .flatten();
        let moves: Vec<Placement> = ids
            .iter()
            .map(|id| {
                let regroup = key
                    .filter(|k| self.group_of(*id) != Some(*k))
                    .and_then(|k| self.group_change(*id, k, before));
                // Same group, another status of the same kind: take the target row's.
                let restate = to_state
                    .filter(|_| manual && before.is_some())
                    .filter(|s| self.state_of_issue(*id) != Some(*s))
                    .map(|s| ("state_id", Value::Id(s)));
                Placement {
                    issue: *id,
                    change: regroup.or(restate),
                }
            })
            .collect();
        // The rows the moved ones will sit among, in list order, without them.
        let order: Option<(Vec<Uuid>, usize)> = manual.then(|| {
            let rows: Vec<Uuid> = self
                .query
                .ids()
                .iter()
                .copied()
                .filter(|i| !ids.contains(i) && (key.is_none() || self.group_of(*i) == key))
                .filter(|i| to_state.is_none() || self.state_of_issue(*i) == to_state)
                .collect();
            let at = before
                .and_then(|b| rows.iter().position(|x| *x == b))
                .unwrap_or(rows.len());
            (rows, at)
        });
        let field = moves.iter().find_map(|m| m.change.as_ref().map(|c| c.0));
        ui::motion::flash(ids.iter().map(|i| i.as_u128()));
        self.place_issues(moves, order, None, cx);
        if let Some(f) = field {
            self.reveal_groups_of(ids, Some(f));
        }
        if let Some(first) = ids.first()
            && let Some(ix) = self.query.ids().iter().position(|x| x == first)
        {
            self.cursor = ix;
        }
        cx.notify();
    }

    fn state_of_issue(&self, id: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .and_then(|r| r.id_field("state_id"))
        })
    }
}
