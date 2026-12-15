//! Leaving a triage queue: accept, decline, mark duplicate or snooze, each with an optional
//! comment, and the team's triage rule.
//! A duplicate picks its original first, then asks for the comment.
//! Owns: `TriageAction`, `TriageDraft`, `Tracklet::{triage_targets, begin_triage,
//! picked_original, finish_triage, toggle_triage_snoozed, set_triage_rule}`. Entry points: the triage page, its keys (`1` `2` `3`
//! `M M` `H`) on a list or an open issue, and Settings > Teams.
//! Not allowed: rendering (`screens/triage/`).
use crate::app::{PickerKind, RelKind, Tracklet};
use crate::data::{View, display_now_ms};
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TriageAction {
    Accept,
    Decline,
    Duplicate,
    Snooze,
}

impl TriageAction {
    pub fn label(self) -> &'static str {
        match self {
            TriageAction::Accept => i18n::t(i18n::MAC_LISTS_ACCEPT),
            TriageAction::Decline => i18n::t(i18n::MAC_LISTS_DECLINE),
            TriageAction::Duplicate => i18n::t(i18n::MAC_LISTS_MARK_DUPLICATE2),
            TriageAction::Snooze => i18n::t(i18n::MAC_LISTS_SNOOZE),
        }
    }
}

/// What the confirm dialog is about.
#[derive(Clone, Debug, Default)]
pub struct TriageDraft {
    pub ids: Vec<Uuid>,
    /// How long a snooze lasts.
    pub days: i64,
    /// The issue the others duplicate.
    pub original: Option<Uuid>,
}

impl Tracklet {
    /// The queued issues an action applies to: the open issue, else the selection, else the row
    /// under the cursor.
    pub(crate) fn triage_targets(&self) -> Vec<Uuid> {
        let chosen: Vec<Uuid> = if let Some(d) = &self.detail {
            vec![d.id]
        } else if !self.multi.is_empty() {
            self.multi.iter().copied().collect()
        } else {
            self.current_id().into_iter().collect()
        };
        chosen
            .into_iter()
            .filter(|id| self.lookup.waiting(*id))
            .collect()
    }

    /// Ask for the comment (and the snooze time) of `action`, or say why it cannot happen yet.
    pub(crate) fn begin_triage(
        &mut self,
        action: TriageAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = self.triage_targets();
        if ids.is_empty() {
            return;
        }
        // Snoozing keeps an issue in the queue; everything else makes it leave.
        let unset = action != TriageAction::Snooze
            && self.sync.read(|c| {
                ids.iter().any(|id| {
                    let Some(r) = c.pool.get(ModelKind::Issue, *id) else {
                        return false;
                    };
                    r.int("priority") == 0
                        && r.id_field("team_id").is_some_and(|t| {
                            let rule = self.lookup.triage_rules.get(&t);
                            rule.is_some_and(|r| r.require_priority)
                        })
                })
            });
        if unset {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_SET_APRIORITY_BEFORE_IT_LEAVES).into(),
                Instant::now(),
            ));
            self.open_picker(PickerKind::Priority, window, cx);
            return;
        }
        if action == TriageAction::Duplicate {
            self.open_picker_for(PickerKind::Relation(RelKind::Duplicate), ids, window, cx);
            self.triage_pick = true;
            return;
        }
        let draft = TriageDraft {
            ids,
            days: 1,
            original: None,
        };
        self.open_triage_dialog(action, draft, cx);
    }

    /// The picker opened for triage chose the original of `ids`: ask for the comment.
    pub(crate) fn picked_original(
        &mut self,
        ids: Vec<Uuid>,
        original: Uuid,
        cx: &mut Context<Self>,
    ) {
        let draft = TriageDraft {
            ids,
            days: 0,
            original: Some(original),
        };
        self.open_triage_dialog(TriageAction::Duplicate, draft, cx);
    }

    /// Apply `action` to the issues of `draft`, with `note` (markdown, may be empty) as a
    /// comment on each.
    pub(crate) fn finish_triage(
        &mut self,
        action: TriageAction,
        draft: &TriageDraft,
        note: &str,
        cx: &mut Context<Self>,
    ) {
        let (ids, days) = (&draft.ids[..], draft.days);
        if !note.trim().is_empty() {
            for id in ids {
                let body = model::markdown::from_markdown(note);
                self.add_comment_body(*id, body, None, cx);
            }
        }
        if let Some(original) = draft.original {
            // Marking a duplicate closes it and takes it out of the queue.
            for id in ids {
                self.add_relation(*id, original, RelKind::Duplicate, cx);
            }
            return;
        }
        let mut ops = vec![];
        for &id in ids {
            let mark = issue_triage_id(id);
            let mut fields = Fields::new();
            if action == TriageAction::Snooze {
                let until = display_now_ms() + days * DAY_MS;
                fields.insert("snoozed_until".into(), Value::Int(until));
                ops.push(Op::Update {
                    model: ModelKind::IssueTriage,
                    id: mark,
                    fields,
                });
                continue;
            }
            ops.push(Op::Delete {
                model: ModelKind::IssueTriage,
                id: mark,
            });
            if let Some(state) = self.triage_status(id, action) {
                fields.insert("state_id".into(), Value::Id(state));
                ops.push(Op::Update {
                    model: ModelKind::Issue,
                    id,
                    fields,
                });
            }
        }
        let (one, other) = match action {
            TriageAction::Accept => (
                i18n::MAC_APP_ISSUES_ACCEPTED_ONE,
                i18n::MAC_APP_ISSUES_ACCEPTED_OTHER,
            ),
            TriageAction::Decline => (
                i18n::MAC_APP_ISSUES_DECLINED_ONE,
                i18n::MAC_APP_ISSUES_DECLINED_OTHER,
            ),
            _ => (
                i18n::MAC_APP_ISSUES_SNOOZED_ONE,
                i18n::MAC_APP_ISSUES_SNOOZED_OTHER,
            ),
        };
        self.begin_row_exit(ids, cx);
        self.mutate_with_undo_toast(ops, i18n::counted(ids.len(), one, other), cx);
    }

    /// The status an accepted or declined issue takes (`None`: the one it has will do).
    fn triage_status(&self, issue: Uuid, action: TriageAction) -> Option<Uuid> {
        let l = &self.lookup;
        let (team, now) = self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, issue)?;
            Some((r.id_field("team_id")?, r.id_field("state_id")?))
        })?;
        let kind = l.states.get(&now).map(|s| s.kind);
        let states = l.states_by_team.get(&team)?;
        let of = |want: i64| {
            let mut found = states.iter().filter_map(|s| l.states.get(s));
            found.find(|s| s.kind == want && !s.name.eq_ignore_ascii_case("duplicate"))
        };
        let to = match action {
            // Out of the backlog (or back from canceled) into the team's first "to do" status.
            TriageAction::Accept => match kind {
                Some(STATE_BACKLOG | STATE_CANCELED) => of(STATE_TODO).map(|s| s.id),
                _ => None,
            },
            _ if kind == Some(STATE_CANCELED) => None,
            _ => of(STATE_CANCELED).map(|s| s.id),
        };
        to.filter(|s| *s != now)
    }

    pub(crate) fn toggle_triage_snoozed(&mut self, cx: &mut Context<Self>) {
        self.triage_snoozed_too = !self.triage_snoozed_too;
        self.rebuild_query(cx);
        cx.notify();
    }

    /// A queued issue created from the triage page goes into that queue.
    pub(crate) fn triage_created(&self, issue: Uuid, team: Uuid) -> Option<Op> {
        if self.view != View::Triage(team) || !self.lookup.triage_on(team) {
            return None;
        }
        let row = IssueTriage {
            id: issue_triage_id(issue),
            team_id: team,
            issue_id: issue,
            snoozed_until: None,
        };
        Some(Op::Insert {
            model: ModelKind::IssueTriage,
            id: row.id,
            fields: row.to_fields(),
        })
    }

    pub(crate) fn set_triage_rule(
        &mut self,
        team: Uuid,
        change: impl FnOnce(&mut crate::data::TriageRule),
        cx: &mut Context<Self>,
    ) {
        let old = self
            .lookup
            .triage_rules
            .get(&team)
            .copied()
            .unwrap_or_default();
        let mut rule = old;
        change(&mut rule);
        if rule == old {
            return;
        }
        let id = team_triage_id(team);
        let row = TeamTriage {
            id,
            team_id: team,
            enabled: rule.enabled,
            require_priority: rule.require_priority,
        };
        let exists = self
            .sync
            .read(|c| c.pool.get(ModelKind::TeamTriage, id).is_some());
        let op = if exists {
            let mut fields = row.to_fields();
            fields.remove("id");
            fields.remove("team_id");
            Op::Update {
                model: ModelKind::TeamTriage,
                id,
                fields,
            }
        } else {
            Op::Insert {
                model: ModelKind::TeamTriage,
                id,
                fields: row.to_fields(),
            }
        };
        self.mutate(vec![op], cx);
    }
}
