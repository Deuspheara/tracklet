//! Which issues a clause holds for, and the values of the relation and date filters.
//! Owns: `Clause::test`, `RELATION_VALUES`, `DATE_VALUES`, `date_start`. Entry points:
//! `Clause::test` (`Filter::matches`, the filter menu's counts).
use super::facts::*;
use super::filter::{Clause, FilterField, Op, Val};
use super::format::{display_now_ms, parse_iso_day};
use super::lookup::Lookup;
use crate::i18n;
use model::*;
use uuid::Uuid;

/// Values of the "Relations" filter, in menu order.
pub const RELATION_VALUES: [&str; 7] = [
    "blocked",
    "blocking",
    "related",
    "duplicate",
    "parent",
    "sub",
    "none",
];

pub(super) fn relation_label(kind: &str) -> &'static str {
    match kind {
        "blocked" => i18n::t(i18n::MAC_LISTS_BLOCKED),
        "blocking" => i18n::t(i18n::MAC_LISTS_BLOCKING),
        "related" => i18n::t(i18n::MAC_LISTS_HAS_RELATED_ISSUES),
        "duplicate" => i18n::t(i18n::MAC_LISTS_DUPLICATE2),
        "parent" => i18n::t(i18n::MAC_LISTS_HAS_SUB_ISSUES),
        "sub" => i18n::t(i18n::MAC_LISTS_IS_ASUB_ISSUE),
        _ => i18n::t(i18n::MAC_LISTS_NO_RELATIONS),
    }
}

/// Relative dates offered by the date filters, as `(value, days ago)`.
pub const DATE_VALUES: [(&str, i64); 5] =
    [("1d", 1), ("1w", 7), ("1m", 30), ("3m", 90), ("1y", 365)];

pub(super) fn date_label(value: &str) -> String {
    match value {
        "1d" => i18n::t(i18n::MAC_LISTS_ONE_DAY_AGO).into(),
        "1w" => i18n::t(i18n::MAC_LISTS_ONE_WEEK_AGO).into(),
        "1m" => i18n::t(i18n::MAC_LISTS_ONE_MONTH_AGO).into(),
        "3m" => i18n::t(i18n::MAC_LISTS_THREE_MONTHS_AGO).into(),
        "1y" => i18n::t(i18n::MAC_LISTS_ONE_YEAR_AGO).into(),
        date => date.to_string(),
    }
}

/// The first day (since 1970) a date value covers: a relative one counted from `today`, or a
/// typed `YYYY-MM-DD`.
pub fn date_start(value: &str, today: i64) -> Option<i64> {
    match DATE_VALUES.iter().find(|(k, _)| *k == value) {
        Some((_, ago)) => Some(today - ago),
        None => parse_iso_day(value),
    }
}

impl Clause {
    fn sat(&self, v: &Val, r: &Row, l: &Lookup, today: i64) -> bool {
        let id = |k: &str| r.id_field(k);
        let me = l.me;
        let person = |who: Option<Uuid>| match v {
            Val::Me => who == Some(me),
            Val::Id(u) => who == Some(*u),
            Val::Unset => who.is_none(),
            _ => false,
        };
        match self.field {
            FilterField::Status => matches!(v, Val::Int(k) if id("state_id")
                .and_then(|s| l.states.get(&s))
                .is_some_and(|s| s.kind == *k)),
            FilterField::Assignee => person(id("assignee_id")),
            FilterField::Creator => person(id("creator_id")),
            FilterField::Priority => matches!(v, Val::Int(p) if r.int("priority") == *p),
            FilterField::Label => match v {
                Val::Id(u) => r.ids("label_ids").contains(u),
                Val::Unset => r.ids("label_ids").is_empty(),
                _ => false,
            },
            FilterField::Project => match v {
                Val::Id(u) => id("project_id") == Some(*u),
                Val::Unset => id("project_id").is_none(),
                _ => false,
            },
            FilterField::Cycle => match v {
                Val::Id(u) => id("cycle_id") == Some(*u),
                Val::Unset => id("cycle_id").is_none(),
                _ => false,
            },
            FilterField::Due => {
                let due = r.get("due_date").and_then(Value::as_int);
                let open = id("state_id")
                    .and_then(|s| l.states.get(&s))
                    .is_none_or(|s| s.kind < STATE_DONE);
                match v {
                    Val::Text(t) => match t.as_str() {
                        "overdue" => open && due.is_some_and(|d| d < today),
                        "today" => due == Some(today),
                        "week" => due.is_some_and(|d| d >= today && d <= today + 7),
                        "none" => due.is_none(),
                        _ => false,
                    },
                    _ => false,
                }
            }
            FilterField::Title => matches!(v, Val::Text(t) if r.str("title")
                .to_lowercase()
                .contains(&t.to_lowercase())),
            FilterField::Team => matches!(v, Val::Id(u) if id("team_id") == Some(*u)),
            FilterField::Triage => l.waiting(r.id),
            FilterField::Estimate => {
                let e = r.get("estimate").and_then(Value::as_int);
                match v {
                    Val::Int(x) => e == Some(*x),
                    Val::Unset => e.is_none(),
                    _ => false,
                }
            }
            FilterField::Delegate => person(id("delegate_agent_id")),
            FilterField::Milestone => l.facts.get().is_some_and(|f| {
                let m = f.milestone.get(&r.id);
                match v {
                    Val::Id(u) => m == Some(u),
                    Val::Unset => m.is_none(),
                    _ => false,
                }
            }),
            FilterField::Subscriber => l.facts.get().is_some_and(|f| {
                let who = match v {
                    Val::Me => return f.mine.contains(&r.id),
                    Val::Id(u) if *u == me => return f.mine.contains(&r.id),
                    Val::Id(u) => Some(*u),
                    _ => None,
                };
                who.is_some_and(|u| {
                    id("creator_id") == Some(u)
                        || id("assignee_id") == Some(u)
                        || f.commenters.get(&r.id).is_some_and(|c| c.contains(&u))
                })
            }),
            FilterField::Relation => l.facts.get().is_some_and(|f| {
                let Val::Text(kind) = v else { return false };
                let flags = f.relations.get(&r.id).copied().unwrap_or(0);
                let (sub, parent) = (id("parent_id").is_some(), f.parents.contains(&r.id));
                match kind.as_str() {
                    "blocked" => flags & REL_BLOCKED != 0,
                    "blocking" => flags & REL_BLOCKING != 0,
                    "related" => flags & REL_RELATED != 0,
                    "duplicate" => flags & REL_DUPLICATE != 0,
                    "parent" => parent,
                    "sub" => sub,
                    "none" => flags == 0 && !sub && !parent,
                    _ => false,
                }
            }),
            FilterField::Links => l.facts.get().is_some_and(|f| {
                let Val::Text(kind) = v else { return false };
                let flags = f.links.get(&r.id).copied().unwrap_or(0);
                match kind.as_str() {
                    "pull_request" => flags & LINK_GITHUB != 0,
                    "file" => flags & LINK_FILE != 0,
                    _ => flags == 0,
                }
            }),
            FilterField::Created | FilterField::Completed => {
                let at = if self.field == FilterField::Created {
                    Some(r.int("created_at"))
                } else {
                    // Finished when it got its done status.
                    id("state_id")
                        .and_then(|s| l.states.get(&s))
                        .filter(|s| s.kind == STATE_DONE)
                        .map(|_| l.activity.of(r).state_since)
                };
                // `test` negates for "before", which must not include issues with no such date.
                let Val::Text(text) = v else { return false };
                let (Some(at), Some(day)) = (at, date_start(text, today)) else {
                    return false;
                };
                at.div_euclid(86_400_000) >= day
            }
            FilterField::TimeInStatus => matches!(v, Val::Int(days)
                if display_now_ms() - l.activity.of(r).state_since
                    >= days.saturating_mul(86_400_000)),
        }
    }
    pub fn test(&self, r: &Row, l: &Lookup, today: i64) -> bool {
        if self.vals.is_empty() {
            return true;
        }
        // "Before" a date asks for issues that have one at all.
        if self.op == Op::IsNot
            && self.field == FilterField::Completed
            && l.states
                .get(&r.id_field("state_id").unwrap_or_default())
                .is_none_or(|s| s.kind != STATE_DONE)
        {
            return false;
        }
        let mut hits = self.vals.iter().map(|v| self.sat(v, r, l, today));
        match self.op {
            Op::Is | Op::Any => hits.any(|h| h),
            Op::IsNot | Op::NoneOf => !hits.any(|h| h),
            Op::All => hits.all(|h| h),
        }
    }
}
