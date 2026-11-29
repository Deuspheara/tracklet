//! One compact record per issue of the analysed view, read from the object pool.
//!
//! Owns: `Fact`, `collect`, `moments`. Completion and start dates come from the server's
//! `IssueHistory` status changes (issues carry no such field): an issue without recorded history
//! has no dates and is left out of durations, never guessed.
//! Entry points: `collect(core, ids, lookup)`.
//! Not allowed: gpui or mutation (runs on a background thread for large views).
use crate::data::Lookup;
use model::*;
use sync_client::ClientCore;
use uuid::Uuid;

/// What insights need to know about one issue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fact {
    pub id: Uuid,
    /// Workflow state kind (0 backlog .. 4 canceled).
    pub kind: i64,
    pub priority: i64,
    pub assignee: Option<Uuid>,
    pub labels: Vec<Uuid>,
    pub project: Option<Uuid>,
    pub cycle: Option<Uuid>,
    pub team: Option<Uuid>,
    pub estimate: Option<i64>,
    /// Milliseconds since the epoch.
    pub created: i64,
    /// When work started (completed issues with history only).
    pub started: Option<i64>,
    /// When it was completed (issues now done, with history only).
    pub done: Option<i64>,
}

/// One status change: when, and the state kinds it left and reached (`None`: unknown state).
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub at: i64,
    pub from: Option<i64>,
    pub to: Option<i64>,
}

/// `(started, completed)` of a completed issue created at `created`. Completed is the latest
/// move into a done state; started is the creation time when the first change leaves a started
/// state (the issue was created in it), else the first move into one.
pub fn moments(created: i64, changes: &mut [Change]) -> (Option<i64>, Option<i64>) {
    changes.sort_by_key(|c| c.at);
    let done = changes
        .iter()
        .rev()
        .find(|c| c.to == Some(STATE_DONE) && c.from != Some(STATE_DONE))
        .map(|c| c.at);
    let Some(done) = done else {
        return (None, None);
    };
    let started = match changes.first() {
        Some(first) if first.from == Some(STATE_STARTED) => Some(created),
        _ => changes
            .iter()
            .find(|c| c.to == Some(STATE_STARTED))
            .map(|c| c.at),
    };
    (started.filter(|s| *s <= done), Some(done))
}

fn kind_of(v: Option<&Value>, l: &Lookup) -> Option<i64> {
    let id = match v? {
        Value::Id(u) => *u,
        Value::Str(s) => Uuid::parse_str(s).ok()?,
        _ => return None,
    };
    l.states.get(&id).map(|s| s.kind)
}

/// The facts of the issues `ids` (rows that left the pool are skipped).
pub fn collect(core: &ClientCore, ids: &[Uuid], l: &Lookup) -> Vec<Fact> {
    let mut changes: Vec<Change> = vec![];
    ids.iter()
        .filter_map(|id| core.pool.get(ModelKind::Issue, *id))
        .map(|r| {
            let kind = r
                .id_field("state_id")
                .and_then(|s| l.states.get(&s))
                .map_or(STATE_TODO, |s| s.kind);
            let created = r.int("created_at");
            let (started, done) = if kind == STATE_DONE {
                changes.clear();
                changes.extend(
                    core.pool
                        .by_index(ModelKind::IssueHistory, "issue_id", r.id)
                        .filter(|h| h.str("field") == "state_id")
                        .map(|h| Change {
                            at: h.int("created_at"),
                            from: kind_of(h.get("from_value"), l),
                            to: kind_of(h.get("to_value"), l),
                        }),
                );
                moments(created, &mut changes)
            } else {
                (None, None)
            };
            Fact {
                id: r.id,
                kind,
                priority: r.int("priority"),
                assignee: r.id_field("assignee_id"),
                labels: r.ids("label_ids").to_vec(),
                project: r.id_field("project_id"),
                cycle: r.id_field("cycle_id"),
                team: r.id_field("team_id"),
                estimate: r.get("estimate").and_then(Value::as_int),
                created,
                started,
                done,
            }
        })
        .collect()
}
