//! Issue mutations: set fields, create, move between states, labels, archive.
//! Owns: `impl Tracklet` methods for this concern. Entry points: mutate, set_field, create_issue.
use crate::app::{CreateState, Tracklet};
use crate::data::{View, today};
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    // ------------------------------------------------------------------ mutations
    pub fn mutate(&mut self, ops: Vec<Op>, cx: &mut Context<Self>) {
        match self.sync.with_core(|c| c.mutate(ops, now_ms())) {
            Ok(_) => {}
            Err(e) => self.toasts.push((e.to_string(), Instant::now())),
        }
        self.after_local(cx);
    }
    /// `mutate`, then say `message` in a toast carrying an Undo button for exactly this change.
    pub fn mutate_with_undo_toast(
        &mut self,
        ops: Vec<Op>,
        message: String,
        cx: &mut Context<Self>,
    ) {
        match self.sync.with_core(|c| c.mutate(ops, now_ms())) {
            Ok(tx) => self.push_undo_toast(message, tx),
            Err(e) => self.toasts.push((e.to_string(), Instant::now())),
        }
        self.after_local(cx);
    }
    pub fn set_field(&mut self, ids: &[Uuid], field: &str, value: Value, cx: &mut Context<Self>) {
        // A cycle belongs to one team: a mixed selection only moves that team's issues.
        let cycle = (field == "cycle_id").then(|| value.as_id()).flatten();
        let ids: Vec<Uuid> = ids
            .iter()
            .copied()
            .filter(|i| {
                cycle.is_none_or(|c| {
                    self.issue_team(*i)
                        .is_none_or(|t| self.lookup.cycle_fits(c, t))
                })
            })
            .collect();
        ui::motion::flash(ids.iter().map(|i| i.as_u128()));
        let ops: Vec<Op> = ids
            .iter()
            .map(|id| {
                let mut f = Fields::new();
                f.insert(field.to_string(), value.clone());
                Op::Update {
                    model: ModelKind::Issue,
                    id: *id,
                    fields: f,
                }
            })
            .collect();
        if !ops.is_empty() {
            self.mutate(ops, cx);
            self.reveal_groups_of(&ids, Some(field));
        }
    }
    pub(in crate::app) fn issue_team(&self, issue: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.id_field("team_id"))
        })
    }
    pub fn create_issue(
        &mut self,
        c: &CreateState,
        title: String,
        desc: String,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let state = c.state.or_else(|| self.lookup.default_state(c.team))?;
        let first_key = self.sync.read(|core| {
            core.pool
                .by_index(ModelKind::Issue, "team_id", c.team)
                .map(|r| r.str("sort_key").to_string())
                .min()
        });
        let id = self.sync.with_core(|core| core.new_id());
        // A repeating issue is due: the chosen date, or one step from today.
        let due = match c.repeat {
            Some((unit, every)) => {
                let now = today();
                let next = || next_occurrence(now, unit, every, now);
                Some(c.due.filter(|d| *d >= now).unwrap_or_else(next))
            }
            None => c.due,
        };
        let issue = Issue {
            id,
            team_id: c.team,
            number: 0,
            title,
            description: LoroBytes(if desc.trim().is_empty() {
                vec![]
            } else {
                richtext::from_plain(&desc)
            }),
            state_id: state,
            priority: c.priority,
            assignee_id: c.assignee,
            delegate_agent_id: None,
            // The draft may have changed team since these were picked.
            label_ids: c
                .labels
                .iter()
                .copied()
                .filter(|l| self.lookup.label_fits(*l, c.team))
                .collect(),
            estimate: c.estimate,
            due_date: due,
            parent_id: c.parent,
            project_id: c.project.or(if let View::Project(p) = &self.view {
                Some(*p)
            } else {
                None
            }),
            cycle_id: match &self.view {
                View::Cycle(cy) if self.lookup.cycle_fits(*cy, c.team) => Some(*cy),
                _ => None,
            },
            sort_key: fracindex::between(None, first_key.as_deref()),
            creator_id: self.me,
            created_at: now_ms(),
            archived_at: None,
        };
        let mut ops = vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: issue.to_fields(),
        }];
        ops.extend(self.triage_created(id, c.team));
        // Sub-issues go in the same transaction: one change, one undo.
        let list = c.sub_issues.read(cx).text().to_string();
        ops.extend(self.sub_issue_ops(id, c.team, issue.project_id, &list));
        let rule = c
            .repeat
            .zip(due)
            .map(|((unit, every), due)| RecurringIssue {
                id: self.sync.with_core(|core| core.new_id()),
                team_id: c.team,
                title: issue.title.clone(),
                description: desc.clone(),
                priority: issue.priority,
                assignee_id: issue.assignee_id,
                label_ids: issue.label_ids.clone(),
                project_id: issue.project_id,
                estimate: issue.estimate,
                unit,
                every,
                anchor: due,
                last_due: due,
                creator_id: self.me,
                created_at: issue.created_at,
            });
        self.mutate(ops, cx);
        if let Some(rule) = rule {
            self.add_recurrence(rule, cx);
        }
        self.reveal_groups_of(&[id], None);
        Some(id)
    }
    pub fn toggle_label(&mut self, ids: &[Uuid], label: Uuid, cx: &mut Context<Self>) {
        // A team label only goes on that team's issues.
        let ids: Vec<Uuid> = ids
            .iter()
            .copied()
            .filter(|i| {
                self.issue_team(*i)
                    .is_some_and(|t| self.lookup.label_fits(label, t))
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        let all_have = self.sync.read(|c| {
            ids.iter().all(|i| {
                c.pool
                    .get(ModelKind::Issue, *i)
                    .is_some_and(|r| r.ids("label_ids").contains(&label))
            })
        });
        let ops: Vec<Op> = self.sync.read(|c| {
            ids.iter()
                .filter_map(|i| {
                    let r = c.pool.get(ModelKind::Issue, *i)?;
                    let mut l: Vec<Uuid> = r.ids("label_ids").to_vec();
                    if all_have {
                        l.retain(|x| *x != label);
                    } else if !l.contains(&label) {
                        l.push(label);
                    }
                    let mut f = Fields::new();
                    f.insert("label_ids".into(), Value::Ids(l));
                    Some(Op::Update {
                        model: ModelKind::Issue,
                        id: *i,
                        fields: f,
                    })
                })
                .collect()
        });
        self.mutate(ops, cx);
    }
    pub fn archive_targets(&mut self, cx: &mut Context<Self>) {
        if matches!(self.view, View::Inbox) {
            return self.archive_notification(cx);
        }
        let ids = self.targets();
        if !ids.is_empty() {
            self.archive_issues(&ids, false, cx);
        }
    }
    pub(in crate::app) fn create_label(
        &mut self,
        name: &str,
        issue: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let team = self
            .create
            .as_ref()
            .map(|c| c.team)
            .or_else(|| {
                issue.and_then(|i| {
                    self.sync.read(|c| {
                        c.pool
                            .get(ModelKind::Issue, i)
                            .and_then(|r| r.id_field("team_id"))
                    })
                })
            })
            .or_else(|| self.current_team())?;
        let id = self.sync.with_core(|c| c.new_id());
        let label = model::Label {
            id,
            // A workspace template's draft has no team: the label is the workspace's.
            team_id: Some(team).filter(|t| !t.is_nil()),
            name: name.to_string(),
            color: ui::theme::DEFAULT_LABEL_HEX.into(),
        };
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::Label,
                id,
                fields: label.to_fields(),
            }],
            cx,
        );
        Some(id)
    }
}
