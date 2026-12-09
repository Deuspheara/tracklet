//! A list's filter, read from the same JSON that saved views store and the desktop writes:
//! clauses, nested groups that match all or any of them, and the single-valued keys of old views.
//!
//! What one clause means is in `clause`; what it needs from other rows in `facts`.
//! Owns: `Filter`.
#[cfg(test)]
mod cases;
mod clause;
mod facts;

pub use clause::Context;
pub use facts::Facts;

use clause::{Clause, Field};
use model::Row;
use serde_json::Value as J;

/// How deep groups may nest below the filter itself.
const GROUP_DEPTH: usize = 3;

#[derive(Debug, Default)]
pub struct Filter {
    clauses: Vec<Clause>,
    /// Match any of the clauses and groups rather than all of them.
    any: bool,
    groups: Vec<Filter>,
}

impl Filter {
    /// Clauses of fields or operators this server does not know are left out.
    pub fn parse(json: &str) -> Option<Filter> {
        let value: J = serde_json::from_str(json).ok()?;
        value.is_object().then(|| Filter::from_value(&value, 0))
    }

    fn from_value(v: &J, depth: usize) -> Filter {
        let list = |key: &str| v[key].as_array().into_iter().flatten();
        let mut clauses = clause::legacy(v);
        clauses.extend(list("clauses").filter_map(Clause::parse));
        Filter {
            clauses,
            any: v["any"].as_bool().unwrap_or(false),
            groups: list("groups")
                .filter(|_| depth < GROUP_DEPTH)
                .map(|g| Filter::from_value(g, depth + 1))
                .collect(),
        }
    }

    /// A group with nothing in it is not a condition: it would satisfy "any" by itself.
    fn is_empty(&self) -> bool {
        self.clauses.iter().all(Clause::is_empty) && self.groups.iter().all(Filter::is_empty)
    }

    pub fn matches(&self, issue: &Row, context: &Context) -> bool {
        let mut parts = self
            .clauses
            .iter()
            .filter(|c| !c.is_empty())
            .map(|c| c.matches(issue, context))
            .chain(
                self.groups
                    .iter()
                    .filter(|g| !g.is_empty())
                    .map(|g| g.matches(issue, context)),
            )
            .peekable();
        if parts.peek().is_none() {
            return true;
        }
        if self.any {
            parts.any(|hit| hit)
        } else {
            parts.all(|hit| hit)
        }
    }

    /// Whether any clause, here or in a group, satisfies `want`.
    fn has(&self, want: &dyn Fn(&Clause) -> bool) -> bool {
        self.clauses.iter().any(want) || self.groups.iter().any(|g| g.has(want))
    }

    /// Whether evaluating it needs rows other than the issue's own.
    pub fn needs_facts(&self) -> bool {
        self.has(&|c| c.field.needs_facts())
    }

    /// Whether it asks for issues waiting in triage, which lists otherwise leave out.
    pub fn asks_for_triage(&self) -> bool {
        self.has(&|c| c.field == Field::Triage && c.asks())
    }
}
