//! Recurring issues (`RecurringIssue`), filed now and then by the server: once the due date of
//! the latest occurrence has passed, the next one is created with the next due date. A server
//! that was away files one, for the first date not yet past.
//! Each goes through the pipeline in its creator's name, so it is numbered, assigned, notified
//! and put in triage like anyone's.
//! A rule can be asked beforehand what it would file next: the same code answers, writing nothing.
//! Owns: `Engine::run_recurrences`, `Engine::preview_recurrence`. Entry points: the server's
//! periodic job, and the web app's preview route.
use super::{Engine, EngineError};
use crate::testkit::{system_ctx, tx};
use model::*;
use protocol::{Op, ServerMsg};
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;

/// The next issue a rule would file: the day it is created and the date it is due, in days
/// since 1970.
#[derive(Debug)]
pub struct NextIssue {
    pub created_on: i64,
    pub due_date: i64,
}

fn live(r: &Row) -> bool {
    r.get("archived_at").is_none_or(Value::is_null)
}

/// The operations that file the occurrence of `rule` due after `today`, from the rows of its
/// workspace.
fn file(rule: &RecurringIssue, rows: &[Row], today: i64, now: i64) -> Option<Vec<Op>> {
    let team = rule.team_id;
    let find = |model, id| rows.iter().find(|r| r.model == model && r.id == id);
    let after = rule.last_due.max(today - 1);
    let due = next_occurrence(rule.anchor, rule.unit, rule.every, after);
    let state = rows
        .iter()
        .filter(|r| r.model == ModelKind::WorkflowState && r.id_field("team_id") == Some(team))
        .min_by_key(|s| (s.int("kind") != STATE_TODO, s.str("position"), s.id))?;
    let last = rows
        .iter()
        .filter(|r| r.model == ModelKind::Issue && r.id_field("team_id") == Some(team))
        .map(|r| r.str("sort_key"))
        .max();
    // What was deleted or moved since the rule was written is left out.
    let label_fits = |id: &Uuid| {
        find(ModelKind::Label, *id).is_some_and(|l| l.id_field("team_id").is_none_or(|t| t == team))
    };
    let project = rule
        .project_id
        .filter(|p| find(ModelKind::Project, *p).is_some_and(live));
    let assignee = rule
        .assignee_id
        .filter(|u| find(ModelKind::User, *u).is_some());
    let mut ops = vec![];
    let id = recurrence_issue_id(rule.id, due);
    if find(ModelKind::Issue, id).is_none() {
        let issue = Issue {
            id,
            team_id: team,
            number: 0,
            title: rule.title.clone(),
            description: LoroBytes(markdown::from_markdown(&rule.description)),
            state_id: state.id,
            priority: rule.priority,
            assignee_id: assignee,
            delegate_agent_id: None,
            label_ids: rule.label_ids.iter().copied().filter(label_fits).collect(),
            estimate: rule.estimate,
            due_date: Some(due),
            parent_id: None,
            project_id: project,
            cycle_id: None,
            sort_key: fracindex::between(last, None),
            creator_id: rule.creator_id,
            created_at: now,
            archived_at: None,
        };
        ops.push(Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: issue.to_fields(),
        });
    }
    ops.push(Op::Update {
        model: ModelKind::RecurringIssue,
        id: rule.id,
        fields: Fields::from([("last_due".to_string(), Value::Int(due))]),
    });
    Some(ops)
}

impl Engine {
    /// What `run_recurrences` would file next for `rule`, saved or not. `None` when its team has
    /// nothing to file into. Writes nothing.
    pub async fn preview_recurrence(
        &self,
        ws: Uuid,
        rule: &RecurringIssue,
    ) -> Result<Option<NextIssue>, EngineError> {
        let now = self.clock.now_ms();
        // Filed on the first run of a day after the last due date.
        let created_on = now.div_euclid(DAY_MS).max(rule.last_due.saturating_add(1));
        let mut read = self.store.begin(ws).await?;
        let states = read.of_kinds(&[ModelKind::WorkflowState]).await?;
        drop(read);
        let ops = file(rule, &states, created_on, now);
        Ok(ops.and_then(|ops| {
            ops.iter().find_map(|op| match op {
                Op::Update { fields, .. } => match fields.get("last_due") {
                    Some(&Value::Int(due_date)) => Some(NextIssue {
                        created_on,
                        due_date,
                    }),
                    _ => None,
                },
                _ => None,
            })
        }))
    }

    /// File every occurrence due in `ws`; returns how many rules moved on.
    pub async fn run_recurrences(&self, ws: Uuid) -> Result<usize, EngineError> {
        let mut read = self.store.begin(ws).await?;
        let now = self.clock.now_ms();
        let today = now.div_euclid(DAY_MS);
        let rules: Vec<RecurringIssue> = read
            .of_kinds(&[ModelKind::RecurringIssue])
            .await?
            .iter()
            .filter_map(|r| r.to_entity::<RecurringIssue>())
            .filter(|r| r.last_due < today)
            .collect();
        if rules.is_empty() {
            return Ok(0);
        }
        // What `file` looks at.
        let rows = read
            .of_kinds(&[
                ModelKind::Issue,
                ModelKind::WorkflowState,
                ModelKind::Label,
                ModelKind::Project,
                ModelKind::User,
            ])
            .await?;
        drop(read);
        let mut done = 0;
        for rule in rules {
            let Some(ops) = file(&rule, &rows, today, now) else {
                continue;
            };
            let ctx = system_ctx(ws, rule.creator_id);
            // One at a time: a rule that no longer applies holds no other back.
            match self.mutate(&ctx, tx(ops)).await? {
                ServerMsg::Ack { .. } => done += 1,
                other => tracing::warn!(%ws, rule = %rule.id, ?other, "recurrence refused"),
            }
        }
        Ok(done)
    }
}
