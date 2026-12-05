//! One condition, `field operator values`, and which issues it holds for. The words and rules are
//! the desktop's (`crates/desktop/src/data/filter*.rs`): a saved view means the same in both.
//! Pure: everything it compares with is in `Context`.
//! Owns: `Clause`, `Field`, `Context`, `date_start`, the legacy keys.
use super::facts::{Facts, LINK_FILE, LINK_GITHUB, Relations};
use model::*;
use serde_json::Value as J;
use std::collections::HashMap;
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;

/// What clauses compare an issue with.
pub struct Context<'a> {
    pub me: Uuid,
    pub now_ms: i64,
    /// The reader's date, as days since 1970-01-01.
    pub today: i64,
    /// The kind of each status.
    pub state_kinds: &'a HashMap<Uuid, i64>,
    /// When each issue got its status; an issue without an entry has had it since it was made.
    pub state_since: &'a HashMap<Uuid, i64>,
    pub facts: &'a Facts,
}

impl Context<'_> {
    pub fn kind(&self, issue: &Row) -> Option<i64> {
        self.state_kinds.get(&issue.id_field("state_id")?).copied()
    }

    pub fn since(&self, issue: &Row) -> i64 {
        self.state_since
            .get(&issue.id)
            .copied()
            .unwrap_or_else(|| issue.int("created_at"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Status,
    Assignee,
    Creator,
    Priority,
    Label,
    Project,
    Cycle,
    Due,
    Title,
    TimeInStatus,
    Triage,
    Estimate,
    Milestone,
    Delegate,
    Subscriber,
    Relation,
    Links,
    Created,
    Completed,
    Team,
}

impl Field {
    fn from_key(key: &str) -> Option<Field> {
        Some(match key {
            "status" => Field::Status,
            "assignee" => Field::Assignee,
            "creator" => Field::Creator,
            "priority" => Field::Priority,
            "label" => Field::Label,
            "project" => Field::Project,
            "cycle" => Field::Cycle,
            "due" => Field::Due,
            "title" => Field::Title,
            "time_in_status" => Field::TimeInStatus,
            "triage" => Field::Triage,
            "estimate" => Field::Estimate,
            "milestone" => Field::Milestone,
            "delegate" => Field::Delegate,
            "subscriber" => Field::Subscriber,
            "relation" => Field::Relation,
            "links" => Field::Links,
            "created" => Field::Created,
            "completed" => Field::Completed,
            "team" => Field::Team,
            _ => return None,
        })
    }

    pub fn needs_facts(self) -> bool {
        matches!(
            self,
            Field::Milestone | Field::Subscriber | Field::Relation | Field::Links | Field::Triage
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Is,
    IsNot,
    Any,
    All,
    NoneOf,
}

impl Op {
    fn from_key(key: &str) -> Option<Op> {
        Some(match key {
            "is" => Op::Is,
            "is_not" => Op::IsNot,
            "any" => Op::Any,
            "all" => Op::All,
            "none" => Op::NoneOf,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Val {
    Id(Uuid),
    Int(i64),
    Me,
    /// "No assignee", "No label" and the like.
    Unset,
    Text(String),
}

impl Val {
    fn parse(v: &J) -> Option<Val> {
        if let Some(i) = v.as_i64() {
            return Some(Val::Int(i));
        }
        if let Some(s) = v.as_str() {
            return Some(match s {
                "me" => Val::Me,
                "none" => Val::Unset,
                _ => Val::Id(Uuid::parse_str(s).ok()?),
            });
        }
        v["t"].as_str().map(|t| Val::Text(t.to_string()))
    }
}

#[derive(Clone, Debug)]
pub struct Clause {
    pub field: Field,
    op: Op,
    vals: Vec<Val>,
}

impl Clause {
    pub fn parse(v: &J) -> Option<Clause> {
        Some(Clause {
            field: Field::from_key(v["f"].as_str()?)?,
            op: Op::from_key(v["o"].as_str()?)?,
            vals: v["v"].as_array()?.iter().filter_map(Val::parse).collect(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.vals.is_empty()
    }

    /// It asks for what it names, rather than for everything else.
    pub fn asks(&self) -> bool {
        self.op == Op::Is && !self.vals.is_empty()
    }

    pub fn matches(&self, issue: &Row, context: &Context) -> bool {
        // "Before" a date asks for issues that have one at all.
        if self.op == Op::IsNot
            && self.field == Field::Completed
            && context.kind(issue) != Some(STATE_DONE)
        {
            return false;
        }
        let mut hits = self.vals.iter().map(|v| self.holds(v, issue, context));
        match self.op {
            Op::Is | Op::Any => hits.any(|h| h),
            Op::IsNot | Op::NoneOf => !hits.any(|h| h),
            Op::All => hits.all(|h| h),
        }
    }

    /// Whether the issue has this one value.
    fn holds(&self, value: &Val, issue: &Row, c: &Context) -> bool {
        let id = |field: &str| issue.id_field(field);
        let int = |field: &str| issue.get(field).and_then(Value::as_int);
        // A field holding one id, or nothing.
        let one = |held: Option<Uuid>| match value {
            Val::Me => held == Some(c.me),
            Val::Id(wanted) => held == Some(*wanted),
            Val::Unset => held.is_none(),
            _ => false,
        };
        match self.field {
            Field::Status => matches!(value, Val::Int(k) if c.kind(issue) == Some(*k)),
            Field::Assignee => one(id("assignee_id")),
            Field::Creator => one(id("creator_id")),
            Field::Delegate => one(id("delegate_agent_id")),
            Field::Project => one(id("project_id")),
            Field::Cycle => one(id("cycle_id")),
            Field::Team => one(id("team_id")),
            Field::Milestone => one(c.facts.milestone.get(&issue.id).copied()),
            Field::Priority => matches!(value, Val::Int(p) if issue.int("priority") == *p),
            Field::Estimate => match value {
                Val::Int(x) => int("estimate") == Some(*x),
                Val::Unset => int("estimate").is_none(),
                _ => false,
            },
            Field::Label => match value {
                Val::Id(label) => issue.ids("label_ids").contains(label),
                Val::Unset => issue.ids("label_ids").is_empty(),
                _ => false,
            },
            Field::Title => matches!(value, Val::Text(t)
                if issue.str("title").to_lowercase().contains(&t.to_lowercase())),
            Field::Triage => c.facts.waiting.contains(&issue.id),
            Field::Due => {
                let (due, today) = (int("due_date"), c.today);
                let Val::Text(preset) = value else {
                    return false;
                };
                match preset.as_str() {
                    "overdue" => {
                        c.kind(issue).is_none_or(|k| k < STATE_DONE)
                            && due.is_some_and(|d| d < today)
                    }
                    "today" => due == Some(today),
                    "week" => due.is_some_and(|d| d >= today && d <= today + 7),
                    "none" => due.is_none(),
                    _ => false,
                }
            }
            Field::Subscriber => {
                let who = match value {
                    Val::Me => c.me,
                    Val::Id(who) => *who,
                    _ => return false,
                };
                let implicit = id("creator_id") == Some(who)
                    || id("assignee_id") == Some(who)
                    || c.facts.follows(who, issue.id, c.me);
                c.facts.following(who, issue.id, c.me, implicit)
            }
            Field::Relation => {
                let Val::Text(kind) = value else {
                    return false;
                };
                let relations = c.facts.relations.get(&issue.id).copied();
                let has = |r: Relations| relations.unwrap_or_default().contains(r);
                let (sub, parent) = (
                    id("parent_id").is_some(),
                    c.facts.parents.contains(&issue.id),
                );
                match kind.as_str() {
                    "blocked" => has(Relations::BLOCKED),
                    "blocking" => has(Relations::BLOCKING),
                    "related" => has(Relations::RELATED),
                    "duplicate" => has(Relations::DUPLICATE),
                    "parent" => parent,
                    "sub" => sub,
                    "none" => relations.is_none() && !sub && !parent,
                    _ => false,
                }
            }
            Field::Links => {
                let Val::Text(kind) = value else {
                    return false;
                };
                let links = c.facts.links.get(&issue.id).copied().unwrap_or(0);
                match kind.as_str() {
                    "pull_request" => links & LINK_GITHUB != 0,
                    "file" => links & LINK_FILE != 0,
                    _ => links == 0,
                }
            }
            Field::Created | Field::Completed => {
                let at = if self.field == Field::Created {
                    Some(issue.int("created_at"))
                } else {
                    // Finished when it got its done status.
                    (c.kind(issue) == Some(STATE_DONE)).then(|| c.since(issue))
                };
                let Val::Text(text) = value else {
                    return false;
                };
                let (Some(at), Some(day)) = (at, date_start(text, c.today)) else {
                    return false;
                };
                at.div_euclid(DAY_MS) >= day
            }
            Field::TimeInStatus => matches!(value, Val::Int(days)
                if c.now_ms - c.since(issue) >= days.saturating_mul(DAY_MS)),
        }
    }
}

/// Old views kept one value per property beside the clauses.
pub fn legacy(v: &J) -> Vec<Clause> {
    let mut found = vec![];
    let mut add = |field, vals: Vec<Val>| {
        if !vals.is_empty() {
            found.push(Clause {
                field,
                op: Op::Is,
                vals,
            });
        }
    };
    let id = |key: &str| {
        v[key]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .map(Val::Id)
    };
    let kinds = v["kinds"].as_array().into_iter().flatten();
    add(
        Field::Status,
        kinds.filter_map(J::as_i64).map(Val::Int).collect(),
    );
    if v["unassigned"].as_bool() == Some(true) {
        add(Field::Assignee, vec![Val::Unset]);
    }
    for (key, field) in [
        ("assignee", Field::Assignee),
        ("label", Field::Label),
        ("project", Field::Project),
        ("cycle", Field::Cycle),
    ] {
        add(field, id(key).into_iter().collect());
    }
    add(
        Field::Priority,
        v["priority"].as_i64().map(Val::Int).into_iter().collect(),
    );
    if v["overdue"].as_bool() == Some(true) {
        add(Field::Due, vec![Val::Text("overdue".into())]);
    }
    let text = v["text"].as_str().filter(|t| !t.is_empty());
    add(
        Field::Title,
        text.map(|t| Val::Text(t.into())).into_iter().collect(),
    );
    found
}

/// The first day (since 1970) a date value covers: so long before `today`, or a `YYYY-MM-DD`.
fn date_start(value: &str, today: i64) -> Option<i64> {
    let ago = match value {
        "1d" => 1,
        "1w" => 7,
        "1m" => 30,
        "3m" => 90,
        "1y" => 365,
        date => return model::iso_day(date),
    };
    Some(today - ago)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
