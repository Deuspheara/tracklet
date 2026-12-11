//! Recurring issues: making one from the composer or an existing issue, changing its cadence,
//! title or next date, and stopping it. The server files the later issues.
//! Owns: `Tracklet::{recurrences, make_recurring, add_recurrence, save_recurrence,
//! stop_recurrence}`. Entry points: the `Recurrence` picker, the composer, team settings.
//! Not allowed: rendering.
use crate::app::{Opt, Tracklet};
use crate::data::{CADENCES, cadence_of, cadence_text, cadence_value, fmt_day, today};
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// The recurring issues of `team`, by title.
    pub(crate) fn recurrences(&self, team: Uuid) -> Vec<RecurringIssue> {
        let mut found: Vec<RecurringIssue> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::RecurringIssue)
                .filter(|r| r.id_field("team_id") == Some(team))
                .filter_map(|r| r.to_entity::<RecurringIssue>())
                .collect()
        });
        found.sort_by(|a, b| (&a.title, a.id).cmp(&(&b.title, b.id)));
        found
    }

    /// Repeat `issue` at a cadence from its due date, giving it one a step from today if it
    /// has none or only a past one.
    pub(crate) fn make_recurring(
        &mut self,
        issue: Uuid,
        cadence: (i64, i64),
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self
            .sync
            .read(|c| c.pool.get(ModelKind::Issue, issue).cloned())
        else {
            return;
        };
        let Some(team) = row.id_field("team_id") else {
            return;
        };
        let (unit, every) = cadence;
        let now = today();
        let held = row.get("due_date").and_then(Value::as_int);
        let due = held
            .filter(|d| *d >= now)
            .unwrap_or_else(|| next_occurrence(now, unit, every, now));
        if held != Some(due) {
            self.set_due_date(&[issue], Some(due), cx);
        }
        let description = match row.get("description") {
            Some(Value::Bytes(b)) => markdown::markdown_of(b),
            _ => String::new(),
        };
        let rule = RecurringIssue {
            id: self.sync.with_core(|c| c.new_id()),
            team_id: team,
            title: row.str("title").into(),
            description,
            priority: row.int("priority"),
            assignee_id: row.id_field("assignee_id"),
            label_ids: row.ids("label_ids").to_vec(),
            project_id: row.id_field("project_id"),
            estimate: row.get("estimate").and_then(Value::as_int),
            unit,
            every,
            anchor: due,
            last_due: due,
            creator_id: self.me,
            created_at: sync_client::runtime::now_ms(),
        };
        self.add_recurrence(rule, cx);
    }

    /// The cadences the picker offers; the composer can also go back to not repeating.
    pub(super) fn recurrence_opts(&self, for_create: bool) -> Vec<Opt> {
        let chosen = self.create.as_ref().and_then(|c| c.repeat);
        let never = for_create.then_some(None);
        never
            .into_iter()
            .chain(CADENCES.map(Some))
            .map(|c| Opt {
                label: c.map_or(i18n::t(i18n::MAC_APP_DOES_NOT_REPEAT).into(), |c| {
                    cadence_text(c.0, c.1)
                }),
                value: c.map_or(Value::Null, cadence_value),
                kind: -1,
                color: None,
                active: for_create && chosen == c,
                toggle: None,
            })
            .collect()
    }

    /// A cadence was picked for the first of `targets`.
    pub(super) fn pick_recurrence(
        &mut self,
        targets: &[Uuid],
        value: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(window, cx);
        if let (Some(cadence), Some(&issue)) = (cadence_of(value), targets.first()) {
            self.make_recurring(issue, cadence, cx);
        }
    }

    pub(crate) fn add_recurrence(&mut self, rule: RecurringIssue, cx: &mut Context<Self>) {
        let message = format!(
            "{} after {}",
            cadence_text(rule.unit, rule.every),
            fmt_day(rule.last_due)
        );
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::RecurringIssue,
                id: rule.id,
                fields: rule.to_fields(),
            }],
            cx,
        );
        self.toasts.push((message, Instant::now()));
        cx.notify();
    }

    /// Change a recurrence: its title, cadence, and the due date of the next issue it files.
    pub(crate) fn save_recurrence(
        &mut self,
        id: Uuid,
        title: &str,
        (unit, every): (i64, i64),
        next: i64,
        cx: &mut Context<Self>,
    ) {
        let fields = Fields::from([
            ("title".to_string(), Value::Str(title.trim().into())),
            ("unit".to_string(), Value::Int(unit)),
            ("every".to_string(), Value::Int(every)),
            // Counted from the chosen date, which is after the current occurrence.
            ("anchor".to_string(), Value::Int(next)),
        ]);
        self.mutate(
            vec![Op::Update {
                model: ModelKind::RecurringIssue,
                id,
                fields,
            }],
            cx,
        );
        cx.notify();
    }

    /// Stop repeating; the issues already filed stay.
    pub(crate) fn stop_recurrence(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.mutate_with_undo_toast(
            vec![Op::Delete {
                model: ModelKind::RecurringIssue,
                id,
            }],
            i18n::t(i18n::MAC_APP_STOPPED_REPEATING).into(),
            cx,
        );
        cx.notify();
    }
}
