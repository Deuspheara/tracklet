//! More about cycles: starting one early, its description, the capacity expected from the last
//! ones, whether started or completed issues join the current one, and archiving.
//! Owns: `Tracklet::{cycle_capacity, cycle_planned, cycle_note, note_cycle_op,
//! start_cycle_now, cycle_auto_add, set_cycle_auto_add, archive_cycle, restore_cycle}`.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::{display_now_ms, today};
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

/// Cycles the capacity is averaged over.
const LOOK_BACK: usize = 3;

/// An amount of work: estimate points when issues carry them, else a number of issues.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CycleLoad {
    pub amount: f32,
    pub points: bool,
}

impl Tracklet {
    /// `(issues, estimate points)` of the cycle's live issues that `keep` accepts by status.
    fn cycle_sum(&self, cycle: Uuid, keep: impl Fn(i64) -> bool) -> (i64, i64) {
        let l = &self.lookup;
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "cycle_id", cycle)
                .filter(|r| {
                    c.pool
                        .get(ModelKind::IssueTrash, issue_trash_id(r.id))
                        .is_none()
                })
                .filter(|r| {
                    r.id_field("state_id")
                        .and_then(|s| l.states.get(&s))
                        .is_some_and(|s| keep(s.kind))
                })
                .fold((0, 0), |(n, points), r| {
                    let estimate = r.get("estimate").and_then(Value::as_int).unwrap_or(0);
                    (n + 1, points + estimate)
                })
        })
    }

    /// What `team` completed per cycle, averaged over its last finished ones.
    pub(crate) fn cycle_capacity(&self, team: Uuid) -> Option<CycleLoad> {
        let now = today();
        let mut past: Vec<(i64, Uuid)> = self
            .lookup
            .cycles
            .iter()
            .filter(|c| c.team == team && c.ends < now)
            .map(|c| (c.ends, c.id))
            .collect();
        past.sort_unstable_by(|a, b| b.cmp(a));
        past.truncate(LOOK_BACK);
        if past.is_empty() {
            return None;
        }
        let done: Vec<(i64, i64)> = past
            .iter()
            .map(|(_, id)| self.cycle_sum(*id, |k| k == STATE_DONE))
            .collect();
        let points = done.iter().any(|(_, p)| *p > 0);
        let total: i64 = done.iter().map(|(n, p)| if points { *p } else { *n }).sum();
        Some(CycleLoad {
            amount: total as f32 / done.len() as f32,
            points,
        })
    }

    /// What is planned into a cycle, in the same unit as `like`.
    pub(crate) fn cycle_planned(&self, cycle: Uuid, like: CycleLoad) -> CycleLoad {
        let (n, points) = self.cycle_sum(cycle, |k| k != STATE_CANCELED);
        CycleLoad {
            amount: if like.points { points } else { n } as f32,
            points: like.points,
        }
    }

    pub(crate) fn cycle_note(&self, cycle: Uuid) -> String {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::CycleNote, cycle_note_id(cycle))
                .map_or_else(String::new, |r| r.str("description").to_string())
        })
    }

    /// The write that makes `description` the cycle's, if it changes anything.
    pub(crate) fn note_cycle_op(&self, cycle: Uuid, team: Uuid, description: &str) -> Option<Op> {
        let description = description.trim();
        if description == self.cycle_note(cycle) {
            return None;
        }
        let (model, id) = (ModelKind::CycleNote, cycle_note_id(cycle));
        let row = CycleNote {
            id,
            team_id: team,
            cycle_id: cycle,
            description: description.into(),
        };
        let mut fields = row.to_fields();
        let exists = self.sync.read(|c| c.pool.get(model, id).is_some());
        Some(if exists {
            fields.retain(|name, _| name == "description");
            Op::Update { model, id, fields }
        } else {
            Op::Insert { model, id, fields }
        })
    }

    /// Start an upcoming cycle today; the one running ends yesterday.
    pub(crate) fn start_cycle_now(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let now = today();
        let l = self.lookup.clone();
        let Some(next) = l.cycles.iter().find(|c| c.id == id && c.starts > now) else {
            return;
        };
        let running = l
            .cycles
            .iter()
            .find(|c| c.team == next.team && c.starts <= now && now <= c.ends);
        if running.is_some_and(|c| c.starts == now) {
            let why = i18n::t(i18n::MAC_APP_THE_CURRENT_CYCLE_STARTED_TODAY_IT);
            self.toasts.push((why.into(), Instant::now()));
            return cx.notify();
        }
        let date = |id: Uuid, field: &str, day: i64| Op::Update {
            model: ModelKind::Cycle,
            id,
            fields: Fields::from([(field.to_string(), Value::Int(day))]),
        };
        let mut ops: Vec<Op> = running
            .map(|c| date(c.id, "ends_at", now - 1))
            .into_iter()
            .collect();
        ops.push(date(id, "starts_at", now));
        let message = i18n::fill(i18n::t(i18n::MAC_APP_CYCLE_STARTED), "name", &next.name);
        self.mutate_with_undo_toast(ops, message, cx);
        cx.notify();
    }

    /// Whether `(started, completed)` issues of the team join its current cycle.
    pub(crate) fn cycle_auto_add(&self, team: Uuid) -> (bool, bool) {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::CycleAutoAdd, cycle_auto_add_id(team))
                .map_or((false, false), |r| {
                    let on = |f| r.get(f) == Some(&Value::Bool(true));
                    (on("started"), on("completed"))
                })
        })
    }

    pub(crate) fn set_cycle_auto_add(
        &mut self,
        team: Uuid,
        (started, completed): (bool, bool),
        cx: &mut Context<Self>,
    ) {
        if self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        let (model, id) = (ModelKind::CycleAutoAdd, cycle_auto_add_id(team));
        let row = CycleAutoAdd {
            id,
            team_id: team,
            started,
            completed,
        };
        let mut fields = row.to_fields();
        let exists = self.sync.read(|c| c.pool.get(model, id).is_some());
        let op = if exists {
            fields.retain(|name, _| matches!(name.as_str(), "started" | "completed"));
            Op::Update { model, id, fields }
        } else {
            Op::Insert { model, id, fields }
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }

    /// Put a finished cycle away; it keeps its issues and can be restored.
    pub(crate) fn archive_cycle(&mut self, cycle: Uuid, cx: &mut Context<Self>) {
        let found = self.lookup.cycles.iter().find(|c| c.id == cycle);
        let Some((team, name, ends)) = found.map(|c| (c.team, c.name.clone(), c.ends)) else {
            return;
        };
        if ends >= today() {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_ONLY_AFINISHED_CYCLE_CAN_BE).into(),
                Instant::now(),
            ));
            return cx.notify();
        }
        let row = CycleArchive {
            id: cycle_archive_id(cycle),
            team_id: team,
            cycle_id: cycle,
            archived_at: display_now_ms(),
        };
        let op = Op::Insert {
            model: ModelKind::CycleArchive,
            id: row.id,
            fields: row.to_fields(),
        };
        self.mutate_with_undo_toast(
            vec![op],
            i18n::fill(i18n::t(i18n::MAC_APP_ARCHIVED), "name", name),
            cx,
        );
    }

    pub(crate) fn restore_cycle(&mut self, cycle: Uuid, cx: &mut Context<Self>) {
        let op = Op::Delete {
            model: ModelKind::CycleArchive,
            id: cycle_archive_id(cycle),
        };
        self.mutate_with_undo_toast(vec![op], i18n::t(i18n::MAC_APP_CYCLE_RESTORED).into(), cx);
    }
}
