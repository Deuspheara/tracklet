//! Per-team automatic closing and archiving (`TeamAutomation`), run now and then by the server.
//!
//! An open issue nobody changed for `close_after_days` moves to the team's canceled status; a
//! finished issue left alone for `archive_after_days` is archived, never while its parent or a
//! sub-issue is open. Issues of a running cycle or of an unfinished project are left alone, as is
//! a parent with open sub-issues. Changes go through the pipeline as the system actor
//! `automation_actor_id`, so they have history, notifications and activity like anyone's.
//! The same run deletes for good the issues deleted more than `TRASH_DAYS` ago.
//! A rule can be tried before it is saved: `preview` runs the same `plan` over a copy of the rows.
//! Owns: `plan`, `preview`, `Engine::run_automations`, `Engine::preview_automation`,
//! `AutomationReport`, `Preview`. Entry points: the server's periodic job and the web API.
use super::{Engine, EngineError};
use crate::testkit::{system_ctx, tx};
use model::*;
use protocol::{Op, ServerMsg};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;
/// Issues changed per transaction, so one run never holds the workspace long.
const BATCH: usize = 50;
/// `Project.state` of a completed and of a canceled project.
const PROJECT_OVER: [i64; 2] = [2, 3];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutomationReport {
    pub closed: usize,
    pub archived: usize,
    /// Deleted issues whose time was up.
    pub purged: usize,
}

/// What is due: issues to close (with the status they move to), to archive, and to delete.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub close: Vec<(Uuid, Uuid)>,
    pub archive: Vec<Uuid>,
    pub purge: Vec<Uuid>,
}

/// The kinds `plan` reads.
const PLANNED_FROM: [ModelKind; 7] = [
    ModelKind::Issue,
    ModelKind::WorkflowState,
    ModelKind::Cycle,
    ModelKind::Project,
    ModelKind::IssueActivity,
    ModelKind::IssueTrash,
    ModelKind::TeamAutomation,
];

fn live(r: &Row) -> bool {
    r.get("archived_at").is_none_or(Value::is_null)
}

/// What is due at `now` among the rows of one workspace.
pub fn plan(rows: &[Row], now: i64) -> Plan {
    use ModelKind as K;
    let mut by: HashMap<K, HashMap<Uuid, &Row>> = HashMap::new();
    for r in rows {
        by.entry(r.model).or_default().insert(r.id, r);
    }
    let get = |k: K, id: Option<Uuid>| by.get(&k)?.get(&id?).copied();
    let all = |k: K| by.get(&k).into_iter().flat_map(|m| m.values().copied());
    let kind = |i: &Row| get(K::WorkflowState, i.id_field("state_id")).map(|s| s.int("kind"));
    // Archived issues are out of the way: neither open nor holding anything up.
    let open = |i: &Row| live(i) && kind(i).is_some_and(|k| k < STATE_DONE);
    let with_open_children: HashSet<Uuid> = all(K::Issue)
        .filter(|i| open(i))
        .filter_map(|i| i.id_field("parent_id"))
        .collect();
    let today = now / DAY_MS;
    let busy = |i: &Row| {
        let running = get(K::Cycle, i.id_field("cycle_id"))
            .is_some_and(|c| c.int("starts_at") <= today && today <= c.int("ends_at"));
        let unfinished = get(K::Project, i.id_field("project_id"))
            .is_some_and(|p| live(p) && !PROJECT_OVER.contains(&p.int("state")));
        running || unfinished
    };
    // Whole days without a change, from the activity row (the creation when there is none).
    let quiet = |i: &Row| {
        let changed = get(K::IssueActivity, Some(issue_activity_id(i.id)))
            .map_or_else(|| i.int("created_at"), |a| a.int("updated_at"));
        now.saturating_sub(changed) / DAY_MS
    };
    // The status a closed issue takes: the first canceled one, "Duplicate" only for want of
    // another.
    let closed_status = |team: Uuid| {
        all(K::WorkflowState)
            .filter(|s| s.id_field("team_id") == Some(team) && s.int("kind") == STATE_CANCELED)
            .min_by_key(|s| {
                let duplicate = s.str("name").eq_ignore_ascii_case("duplicate");
                (duplicate, s.str("position"), s.id)
            })
            .map(|s| s.id)
    };
    let overdue = all(K::IssueTrash).filter(|t| now - t.int("deleted_at") >= TRASH_DAYS * DAY_MS);
    let mut plan = Plan {
        purge: overdue.filter_map(|t| t.id_field("issue_id")).collect(),
        ..Plan::default()
    };
    plan.purge.sort_unstable();
    for rule in all(K::TeamAutomation) {
        let Some(team) = rule.id_field("team_id") else {
            continue;
        };
        let close_after = rule.int("close_after_days");
        let archive_after = rule.int("archive_after_days");
        let canceled = closed_status(team);
        for issue in all(K::Issue).filter(|i| i.id_field("team_id") == Some(team) && live(i)) {
            if busy(issue) || with_open_children.contains(&issue.id) {
                continue;
            }
            if open(issue) {
                if close_after > 0
                    && quiet(issue) >= close_after
                    && let Some(to) = canceled
                {
                    plan.close.push((issue.id, to));
                }
                continue;
            }
            let under_open_parent = get(K::Issue, issue.id_field("parent_id")).is_some_and(&open);
            if archive_after > 0
                && kind(issue).is_some()
                && quiet(issue) >= archive_after
                && !under_open_parent
            {
                plan.archive.push(issue.id);
            }
        }
    }
    plan.close.sort_unstable();
    plan.archive.sort_unstable();
    plan
}

/// The issues of one team that its rule would close and archive.
#[derive(Debug, Default, PartialEq)]
pub struct Preview {
    pub close: Vec<Uuid>,
    pub archive: Vec<Uuid>,
}

/// What would happen to the team of `rule` if it were saved now, over `rows`, a copy of the
/// workspace's. One run can make more issues due (a parent whose last open sub-issue it closed),
/// so runs follow one another on the copy until nothing is left. The other teams' saved rules run
/// beside it, and so does the purge of the trash, as on the server; neither is reported.
pub fn preview(mut rows: Vec<Row>, rule: &TeamAutomation, now: i64) -> Preview {
    use ModelKind as K;
    rows.retain(|r| r.model != K::TeamAutomation || r.id_field("team_id") != Some(rule.team_id));
    rows.push(Row::new(K::TeamAutomation, rule.id, rule.to_fields()));
    let own: HashSet<Uuid> = rows
        .iter()
        .filter(|r| r.model == K::Issue && r.id_field("team_id") == Some(rule.team_id))
        .map(|r| r.id)
        .collect();
    let mut out = Preview::default();
    loop {
        let due = plan(&rows, now);
        if due == Plan::default() {
            break;
        }
        out.close
            .extend(due.close.iter().map(|c| c.0).filter(|id| own.contains(id)));
        out.archive
            .extend(due.archive.iter().filter(|id| own.contains(id)));
        apply(&mut rows, &due, now);
    }
    out.close.sort_unstable();
    out.archive.sort_unstable();
    out
}

/// Do to the copy what a run does to the rows `plan` reads.
fn apply(rows: &mut Vec<Row>, due: &Plan, now: i64) {
    use ModelKind as K;
    let closed: HashMap<Uuid, Uuid> = due.close.iter().copied().collect();
    let archived: HashSet<Uuid> = due.archive.iter().copied().collect();
    let purged: HashSet<Uuid> = due.purge.iter().copied().collect();
    rows.retain(|r| match r.model {
        K::Issue => !purged.contains(&r.id),
        K::IssueTrash => !r.id_field("issue_id").is_some_and(|i| purged.contains(&i)),
        _ => true,
    });
    let changed: HashSet<Uuid> = closed.keys().chain(&archived).copied().collect();
    // Both are changes: the issue is no longer quiet.
    let activity: HashSet<Uuid> = changed.iter().map(|&i| issue_activity_id(i)).collect();
    rows.retain(|r| r.model != K::IssueActivity || !activity.contains(&r.id));
    for r in rows.iter_mut().filter(|r| r.model == K::Issue) {
        if let Some(&to) = closed.get(&r.id) {
            r.fields.insert("state_id".into(), Value::Id(to));
        }
        if archived.contains(&r.id) {
            r.fields.insert("archived_at".into(), Value::Int(now));
        }
    }
    rows.extend(changed.iter().map(|&issue| {
        let fields = Fields::from([("updated_at".to_string(), Value::Int(now))]);
        Row::new(K::IssueActivity, issue_activity_id(issue), fields)
    }));
}

impl Engine {
    /// What the rule of a team would do in `ws` if it were saved now. Reads only: the storage
    /// transaction is dropped, never committed.
    pub async fn preview_automation(
        &self,
        ws: Uuid,
        rule: &TeamAutomation,
    ) -> Result<Preview, EngineError> {
        let now = self.clock.now_ms();
        let mut read = self.store.begin(ws).await?;
        let rows = read.of_kinds(&PLANNED_FROM).await?;
        drop(read);
        Ok(preview(rows, rule, now))
    }

    /// Close, archive and purge what is due in `ws`.
    pub async fn run_automations(&self, ws: Uuid) -> Result<AutomationReport, EngineError> {
        use ModelKind as K;
        let now = self.clock.now_ms();
        let mut read = self.store.begin(ws).await?;
        let work = read.of_kinds(&[K::TeamAutomation, K::IssueTrash]).await?;
        let ruled = work.iter().any(|r| {
            r.model == K::TeamAutomation
                && (r.int("close_after_days") > 0 || r.int("archive_after_days") > 0)
        });
        // Without a rule only the trash can have work, and it says so itself.
        let rows = if ruled {
            read.of_kinds(&PLANNED_FROM).await?
        } else {
            work
        };
        drop(read);
        let due = plan(&rows, now);
        let close = due.close.iter().map(|&(id, to)| Op::Update {
            model: ModelKind::Issue,
            id,
            fields: Fields::from([("state_id".to_string(), Value::Id(to))]),
        });
        let archive = due.archive.iter().map(|&id| Op::Archive {
            model: ModelKind::Issue,
            id,
        });
        let purge = due.purge.iter().map(|&id| Op::Delete {
            model: ModelKind::Issue,
            id,
        });
        let ops: Vec<Op> = close.chain(archive).chain(purge).collect();
        let ctx = system_ctx(ws, automation_actor_id(ws));
        let mut done = AutomationReport::default();
        for batch in ops.chunks(BATCH) {
            match self.mutate(&ctx, tx(batch.to_vec())).await? {
                ServerMsg::Ack { .. } => {
                    for op in batch {
                        match op {
                            Op::Archive { .. } => done.archived += 1,
                            Op::Delete { .. } => done.purged += 1,
                            _ => done.closed += 1,
                        }
                    }
                }
                // Something changed between the read and the write: the next run looks again.
                other => tracing::warn!(%ws, ?other, "automation refused"),
            }
        }
        Ok(done)
    }
}
