//! "Remind me about this": one reminder per issue and person. The server turns a due one into
//! an inbox notification.
//! Owns: `Tracklet::{reminder_of, set_reminder, clear_reminder, reminder_opts,
//! pick_reminder}`. Entry points: the `Reminder` picker.
//! Not allowed: rendering.
use crate::app::{Opt, Tracklet};
use crate::data::{display_now_ms, fmt_day, reminder_choices, reminder_label};
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

const DAY_MS: i64 = 86_400_000;

impl Tracklet {
    /// When I asked to be reminded of `issue`, if I did.
    pub(crate) fn reminder_of(&self, issue: Uuid) -> Option<i64> {
        let id = reminder_id(self.me, issue);
        self.sync
            .read(|c| c.pool.get(ModelKind::Reminder, id).map(|r| r.int("due_at")))
    }

    pub(crate) fn set_reminder(&mut self, issue: Uuid, at: i64, cx: &mut Context<Self>) {
        let id = reminder_id(self.me, issue);
        let model = ModelKind::Reminder;
        let op = if self.reminder_of(issue).is_some() {
            Op::Update {
                model,
                id,
                fields: Fields::from([("due_at".to_string(), Value::Int(at))]),
            }
        } else {
            let row = Reminder {
                id,
                user_id: self.me,
                issue_id: issue,
                due_at: at,
                queue_id: self.sync.with_core(|c| c.workspace_id),
                created_at: sync_client::runtime::now_ms(),
            };
            Op::Insert {
                model,
                id,
                fields: row.to_fields(),
            }
        };
        self.mutate(vec![op], cx);
        let day = fmt_day(at.div_euclid(DAY_MS));
        self.toasts.push((
            i18n::fill(i18n::t(i18n::MAC_APP_REMINDER_SET), "day", day),
            Instant::now(),
        ));
        cx.notify();
    }

    pub(crate) fn clear_reminder(&mut self, issue: Uuid, cx: &mut Context<Self>) {
        if self.reminder_of(issue).is_none() {
            return;
        }
        let id = reminder_id(self.me, issue);
        let model = ModelKind::Reminder;
        self.mutate_with_undo_toast(
            vec![Op::Delete { model, id }],
            i18n::t(i18n::MAC_APP_REMINDER_REMOVED).into(),
            cx,
        );
        cx.notify();
    }

    /// The times offered for the first of `targets`, and removing the one it has.
    pub(super) fn reminder_opts(&self, targets: &[Uuid]) -> Vec<Opt> {
        let opt = |label: String, value: Value| Opt {
            label,
            value,
            kind: -1,
            color: None,
            active: false,
            toggle: None,
        };
        let mut all: Vec<Opt> = reminder_choices(display_now_ms())
            .into_iter()
            .map(|(label, at)| opt(reminder_label(label).into(), Value::Int(at)))
            .collect();
        if let Some(at) = targets.first().and_then(|i| self.reminder_of(*i)) {
            let day = fmt_day(at.div_euclid(DAY_MS));
            all.push(opt(
                i18n::fill(i18n::t(i18n::MAC_APP_REMOVE_REMINDER), "day", day),
                Value::Null,
            ));
        }
        all
    }

    pub(super) fn pick_reminder(
        &mut self,
        targets: &[Uuid],
        value: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(window, cx);
        let Some(&issue) = targets.first() else {
            return;
        };
        match value.as_int() {
            Some(at) => self.set_reminder(issue, at, cx),
            None => self.clear_reminder(issue, cx),
        }
    }
}
