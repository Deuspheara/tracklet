//! CSV import: map a file's columns, dry run, write the issues in batches, report them and
//! remove them again (`import_file.rs` chooses and reads the file).
//! Owns: `impl Tracklet` methods for this concern. Entry points: open_import, set_import_column,
//! set_import_team, toggle_import_labels, run_import, stop_import, undo_import, dismiss_import.
//! Invariant: the file is read and planned off the UI thread; writes go in batches with a frame
//! between them. Imports stay out of the undo history (one ⌘Z would remove a random batch):
//! `undo_import` removes everything the import created.
use crate::app::{
    ImportProgress, ImportReport, ImportStage, ImportState, ImportUndo, Overlay, Tracklet,
};
use crate::data::*;
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use std::collections::HashSet;
use std::sync::Arc;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

/// Operations per transaction (the server takes 200).
const BATCH_OPS: usize = 100;
/// Description bytes per transaction.
const BATCH_BYTES: usize = 512 << 10;

/// `n` ascending sort keys below `upper`, short however many there are.
fn keys_below(upper: Option<&str>, n: usize) -> Vec<String> {
    fn fill(lo: Option<&str>, hi: Option<&str>, n: usize, out: &mut Vec<String>) {
        if n == 0 {
            return;
        }
        let key = fracindex::between(lo, hi);
        let left = n / 2;
        fill(lo, Some(&key), left, out);
        out.push(key.clone());
        fill(Some(&key), hi, n - left - 1, out);
    }
    let mut out = Vec::with_capacity(n);
    fill(None, upper, n, &mut out);
    out
}

impl Tracklet {
    /// Show the import dialog: where it was left, or ready for a file.
    pub fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(team) = self.current_team() else {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_CREATE_ATEAM_FIRST).into(),
                Instant::now(),
            ));
            cx.notify();
            return;
        };
        let resume = self.import.as_ref().is_some_and(|i| match &i.stage {
            ImportStage::Running(_) => true,
            ImportStage::Report(r) => !i.dismissed || r.undo == ImportUndo::Running,
            ImportStage::Mapping(_) => !i.dismissed,
            ImportStage::Pick { .. } | ImportStage::Reading { .. } => false,
        });
        if !resume {
            self.import = Some(ImportState {
                stage: ImportStage::Pick { error: None },
                team,
                create_labels: false,
                menu: None,
                focus: cx.focus_handle(),
                generation: 0,
                dismissed: false,
            });
        }
        self.overlay = Overlay::Import;
        if let Some(i) = &self.import {
            window.focus(&i.focus, cx);
        }
        cx.notify();
    }

    /// Back to choosing a file, forgetting the file or report shown.
    pub fn restart_import(&mut self, cx: &mut Context<Self>) {
        if let Some(i) = &mut self.import
            && !matches!(i.stage, ImportStage::Running(_))
        {
            i.generation += 1;
            i.menu = None;
            i.stage = ImportStage::Pick { error: None };
        }
        cx.notify();
    }

    /// Close the dialog and forget the finished import.
    pub fn dismiss_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = &mut self.import {
            i.dismissed = true;
        }
        self.close_overlay(window, cx);
    }

    /// Feed `field` from column `column` (taking it away from any other column), or ignore it.
    pub fn set_import_column(
        &mut self,
        column: usize,
        field: Option<ImportField>,
        cx: &mut Context<Self>,
    ) {
        let Some(ImportStage::Mapping(m)) = self.import.as_mut().map(|i| &mut i.stage) else {
            return;
        };
        if field.is_some() {
            for c in m.columns.iter_mut().filter(|c| **c == field) {
                *c = None;
            }
        }
        if let Some(c) = m.columns.get_mut(column) {
            *c = field;
        }
        self.replan_import(cx);
    }

    pub fn set_import_team(&mut self, team: Uuid, cx: &mut Context<Self>) {
        if let Some(i) = &mut self.import {
            i.team = team;
            self.replan_import(cx);
        }
    }

    pub fn toggle_import_labels(&mut self, cx: &mut Context<Self>) {
        if let Some(i) = &mut self.import {
            i.create_labels = !i.create_labels;
            self.replan_import(cx);
        }
    }

    /// What `team` offers to imported rows.
    pub(crate) fn import_context(&self, team: Uuid) -> Option<ImportContext> {
        let l = &self.lookup;
        let states = l
            .states_by_team
            .get(&team)?
            .iter()
            .filter_map(|s| l.states.get(s))
            .map(|s| (s.id, s.name.clone(), s.kind))
            .collect();
        let mut labels: Vec<_> = l
            .labels
            .values()
            .filter(|x| x.team.is_none_or(|t| t == team))
            .collect();
        labels.sort_by_key(|x| (x.team.is_none(), x.name.clone(), x.id));
        let existing = self.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .filter(|r| r.int("number") > 0)
                .map(|r| (l.identifier(r).to_uppercase(), r.id))
                .collect()
        });
        Some(ImportContext {
            states,
            default_state: l.default_state(team)?,
            users: l
                .users
                .values()
                .map(|u| (u.id, u.name.clone(), u.email.clone()))
                .collect(),
            labels: labels.iter().map(|x| (x.id, x.name.clone())).collect(),
            projects: l.projects.iter().map(|p| (p.id, p.name.clone())).collect(),
            existing,
        })
    }

    /// Run the dry run again in the background.
    pub(crate) fn replan_import(&mut self, cx: &mut Context<Self>) {
        let Some(team) = self.import.as_ref().map(|i| i.team) else {
            return;
        };
        let context = self.import_context(team);
        let Some(i) = &mut self.import else { return };
        i.generation += 1;
        let (generation, create) = (i.generation, i.create_labels);
        let ImportStage::Mapping(m) = &mut i.stage else {
            return;
        };
        m.plan = None;
        let (table, columns) = (m.table.clone(), m.columns.clone());
        cx.notify();
        let Some(context) = context else { return };
        cx.spawn(async move |this, cx| {
            let planned = cx
                .background_executor()
                .spawn(async move { plan(&table, &columns, &context, create) })
                .await;
            this.update(cx, |t, cx| {
                let current = t.import.as_mut().filter(|i| i.generation == generation);
                if let Some(ImportStage::Mapping(m)) = current.map(|i| &mut i.stage) {
                    m.plan = Some(Arc::new(planned));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The transactions that create `plan` in `team`, and how many issues they hold.
    fn import_batches(&mut self, plan: &Plan, team: Uuid) -> (Vec<Vec<Op>>, usize) {
        let (ids, labels): (Vec<Uuid>, Vec<Uuid>) = self.sync.with_core(|c| {
            let ids = plan.issues.iter().map(|_| c.new_id()).collect();
            (ids, plan.new_labels.iter().map(|_| c.new_id()).collect())
        });
        let first = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "team_id", team)
                .map(|r| r.str("sort_key").to_string())
                .min()
        });
        let keys = keys_below(first.as_deref(), ids.len());
        let label_ops = plan.new_labels.iter().zip(&labels).map(|(name, id)| {
            let label = Label {
                id: *id,
                team_id: Some(team),
                name: name.clone(),
                color: ui::theme::DEFAULT_LABEL_HEX.into(),
            };
            Op::Insert {
                model: ModelKind::Label,
                id: *id,
                fields: label.to_fields(),
            }
        });
        let mut batches: Vec<Vec<Op>> = vec![];
        let all: Vec<Op> = label_ops.collect();
        batches.extend(all.chunks(BATCH_OPS).map(<[Op]>::to_vec));
        let (mut batch, mut bytes) = (vec![], 0);
        let now = now_ms();
        for ((p, id), sort_key) in plan.issues.iter().zip(&ids).zip(keys) {
            let issue = Issue {
                id: *id,
                team_id: team,
                number: 0,
                title: p.title.clone(),
                description: LoroBytes(p.description.clone()),
                state_id: p.state,
                priority: p.priority,
                assignee_id: p.assignee,
                delegate_agent_id: None,
                label_ids: p
                    .labels
                    .iter()
                    .map(|l| match l {
                        LabelRef::Existing(id) => *id,
                        LabelRef::New(i) => labels[*i],
                    })
                    .collect(),
                estimate: p.estimate,
                due_date: p.due,
                parent_id: p.parent.map(|parent| match parent {
                    ParentRef::Planned(i) => ids[i],
                    ParentRef::Existing(id) => id,
                }),
                project_id: p.project,
                cycle_id: None,
                sort_key,
                creator_id: self.me,
                created_at: p.created.unwrap_or(now),
                archived_at: None,
            };
            if batch.len() >= BATCH_OPS || bytes + p.description.len() > BATCH_BYTES {
                if !batch.is_empty() {
                    batches.push(std::mem::take(&mut batch));
                }
                bytes = 0;
            }
            bytes += p.description.len();
            batch.push(Op::Insert {
                model: ModelKind::Issue,
                id: *id,
                fields: issue.to_fields(),
            });
        }
        if !batch.is_empty() {
            batches.push(batch);
        }
        (batches, ids.len())
    }

    /// Create what the dry run shows.
    pub fn run_import(&mut self, cx: &mut Context<Self>) {
        let Some(i) = &self.import else { return };
        let ImportStage::Mapping(m) = &i.stage else {
            return;
        };
        let Some(plan) = m.plan.clone().filter(|p| !p.issues.is_empty()) else {
            return;
        };
        let (team, file) = (i.team, m.file.clone());
        let (batches, planned) = self.import_batches(&plan, team);
        let mut report = ImportReport {
            file,
            created: vec![],
            labels: vec![],
            planned,
            skipped: plan.skipped.clone(),
            notes: plan.notes.clone(),
            stopped: None,
            undo: ImportUndo::No,
        };
        let Some(i) = &mut self.import else { return };
        i.generation += 1;
        i.menu = None;
        i.stage = ImportStage::Running(ImportProgress {
            done: 0,
            total: planned,
            stop: false,
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            for batch in batches {
                let step = this.update(cx, |t, cx| {
                    let running = t.import.as_ref().map(|i| &i.stage);
                    if matches!(running, Some(ImportStage::Running(p)) if p.stop) {
                        report.stopped =
                            Some(i18n::t(i18n::MAC_IMPORT_STOPPED_BEFORE_THE_END).into());
                        return false;
                    }
                    let made: Vec<(ModelKind, Uuid)> = batch.iter().map(Op::target).collect();
                    let sent = t.sync.with_core(|c| c.mutate_untracked(batch, now_ms()));
                    if let Err(e) = sent {
                        report.stopped = Some(i18n::fill(
                            i18n::t(i18n::MAC_IMPORT_BATCH_REFUSED),
                            "error",
                            e,
                        ));
                        return false;
                    }
                    for (model, id) in made {
                        match model {
                            ModelKind::Label => report.labels.push(id),
                            _ => report.created.push(id),
                        }
                    }
                    if let Some(ImportStage::Running(p)) = t.import.as_mut().map(|i| &mut i.stage) {
                        p.done = report.created.len();
                    }
                    t.after_local(cx);
                    true
                });
                if !step.unwrap_or(false) {
                    break;
                }
                cx.background_executor().timer(ui::motion::FRAME).await;
            }
            this.update(cx, |t, cx| t.finish_import(report, cx)).ok();
        })
        .detach();
    }

    fn finish_import(&mut self, report: ImportReport, cx: &mut Context<Self>) {
        let n = report.created.len();
        if self.overlay != Overlay::Import {
            let said = match n {
                1 => i18n::t(i18n::MAC_APP_IMPORTED_ONE),
                _ => i18n::t(i18n::MAC_APP_IMPORTED_OTHER),
            };
            self.toasts
                .push((i18n::fill(said, "count", n), Instant::now()));
        }
        if let Some(i) = &mut self.import {
            i.stage = ImportStage::Report(Box::new(report));
        }
        cx.notify();
    }

    /// Stop a running import after its current batch.
    pub fn stop_import(&mut self, cx: &mut Context<Self>) {
        if let Some(ImportStage::Running(p)) = self.import.as_mut().map(|i| &mut i.stage) {
            p.stop = true;
        }
        cx.notify();
    }

    /// Remove every issue the reported import created (edits made to them since go too), and
    /// the labels it created that nothing else uses.
    pub fn undo_import(&mut self, cx: &mut Context<Self>) {
        let Some(ImportStage::Report(report)) = self.import.as_mut().map(|i| &mut i.stage) else {
            return;
        };
        if report.undo != ImportUndo::No {
            return;
        }
        report.undo = ImportUndo::Running;
        let (created, labels) = (report.created.clone(), report.labels.clone());
        let present: Vec<Uuid> = self.sync.read(|c| {
            created
                .iter()
                .rev()
                .copied()
                .filter(|id| c.pool.get(ModelKind::Issue, *id).is_some())
                .collect()
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let mut removed = 0;
            for chunk in present.chunks(BATCH_OPS) {
                let step = this.update(cx, |t, cx| {
                    let ops = t.delete_ops(ModelKind::Issue, chunk);
                    let n = ops.len();
                    let sent = n == 0
                        || t.sync
                            .with_core(|c| c.mutate_untracked(ops, now_ms()))
                            .is_ok();
                    t.after_local(cx);
                    if sent { n } else { 0 }
                });
                let Ok(n) = step else { return };
                removed += n;
                cx.background_executor().timer(ui::motion::FRAME).await;
            }
            this.update(cx, |t, cx| {
                let unused: Vec<Uuid> = t.sync.read(|c| {
                    let used: HashSet<Uuid> = c
                        .pool
                        .all(ModelKind::Issue)
                        .flat_map(|r| r.ids("label_ids").iter().copied())
                        .collect();
                    let free = |l: &Uuid| !used.contains(l);
                    labels.iter().copied().filter(free).collect()
                });
                for chunk in unused.chunks(BATCH_OPS) {
                    let ops = t.delete_ops(ModelKind::Label, chunk);
                    if !ops.is_empty() {
                        let _ = t.sync.with_core(|c| c.mutate_untracked(ops, now_ms()));
                    }
                }
                if let Some(ImportStage::Report(r)) = t.import.as_mut().map(|i| &mut i.stage) {
                    r.undo = ImportUndo::Done(removed);
                }
                t.after_local(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Delete ops for those of `ids` that still exist.
    fn delete_ops(&self, model: ModelKind, ids: &[Uuid]) -> Vec<Op> {
        self.sync.read(|c| {
            ids.iter()
                .filter(|id| c.pool.get(model, **id).is_some())
                .map(|id| Op::Delete { model, id: *id })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_keys_stay_short_and_ordered_below_the_first_issue() {
        let first = fracindex::first();
        let keys = keys_below(Some(&first), 5000);
        assert_eq!(keys.len(), 5000);
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        assert!(keys.last().unwrap() < &first);
        assert!(keys.iter().all(|k| k.len() <= fracindex::REBALANCE_LEN));
    }
}
