//! The filter of a list: its clauses and nested groups, the single-valued keys the tab pills
//! set, matching, description and the JSON saved views store.
//! Owns: `Filter`, `GROUP_DEPTH`. Entry points: `Filter::matches`, `Filter::describe`,
//! `Filter::to_json`, `Filter::from_json`, `Filter::flat`.
use super::filter::{Clause, FilterField, Op, Val};
use super::lookup::Lookup;
use crate::i18n;
use model::*;
use std::collections::BTreeSet;
use uuid::Uuid;

/// How deep groups may nest below the filter itself.
pub const GROUP_DEPTH: usize = 3;

/// Active filters. The single-valued legacy fields (`kinds`, `assignee`, ...) are what the tab
/// pills and palette commands set; [`Filter::migrate`] turns them into `clauses`, which is the
/// model the filter bar edits. `any` switches the whole set from AND to OR.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Filter {
    pub kinds: BTreeSet<i64>,
    pub assignee: Option<Uuid>,
    pub unassigned: bool,
    pub label: Option<Uuid>,
    pub priority: Option<i64>,
    pub project: Option<Uuid>,
    pub cycle: Option<Uuid>,
    pub overdue: bool,
    pub text: String,
    pub clauses: Vec<Clause>,
    pub any: bool,
    /// Nested groups, each matching all or any of its own clauses and groups.
    pub groups: Vec<Filter>,
}

impl Filter {
    fn legacy_empty(&self) -> bool {
        self.kinds.is_empty()
            && self.assignee.is_none()
            && !self.unassigned
            && self.label.is_none()
            && self.priority.is_none()
            && self.project.is_none()
            && self.cycle.is_none()
            && !self.overdue
            && self.text.is_empty()
    }
    pub fn is_empty(&self) -> bool {
        self.legacy_empty() && self.clauses.is_empty() && self.groups.iter().all(Filter::is_empty)
    }

    /// Every clause with the path of the group that holds it: this level's first, then each
    /// group's in turn. The filter bar numbers its chips in this order.
    pub fn flat(&self) -> Vec<(Vec<usize>, Clause)> {
        let mut out: Vec<(Vec<usize>, Clause)> = self
            .all_clauses()
            .into_iter()
            .map(|c| (vec![], c))
            .collect();
        for (g, group) in self.groups.iter().enumerate() {
            out.extend(group.flat().into_iter().map(|(mut path, c)| {
                path.insert(0, g);
                (path, c)
            }));
        }
        out
    }

    /// The group at `path` (this filter for an empty path).
    pub fn group_mut(&mut self, path: &[usize]) -> Option<&mut Filter> {
        match path.split_first() {
            None => Some(self),
            Some((g, rest)) => self.groups.get_mut(*g)?.group_mut(rest),
        }
    }

    /// The group at `path`, adding the (empty, "any of") groups missing along the way.
    pub fn group_or_new(&mut self, path: &[usize]) -> &mut Filter {
        let Some((g, rest)) = path.split_first() else {
            return self;
        };
        let at = (*g).min(self.groups.len());
        if at == self.groups.len() {
            self.groups.push(Filter {
                any: true,
                ..Default::default()
            });
        }
        self.groups[at].group_or_new(rest)
    }

    /// The clause list holding chip `i` of `flat`, and the chip's place in it.
    pub fn list_of(&mut self, i: usize) -> Option<(&mut Vec<Clause>, usize)> {
        self.migrate();
        let path = self.flat().get(i)?.0.clone();
        let first = self.flat().iter().position(|(p, _)| *p == path)?;
        Some((&mut self.group_mut(&path)?.clauses, i - first))
    }

    /// Drop clauses left without values, then groups left without anything.
    pub fn prune(&mut self) {
        self.clauses
            .retain(|c| !c.vals.is_empty() || c.field == FilterField::Title);
        for g in &mut self.groups {
            g.prune();
        }
        self.groups.retain(|g| !g.is_empty());
    }

    /// Whether any clause, here or in a group, satisfies `want`.
    pub fn has(&self, want: &dyn Fn(&Clause) -> bool) -> bool {
        self.all_clauses().iter().any(want) || self.groups.iter().any(|g| g.has(want))
    }
    /// Legacy single-valued fields as clauses.
    fn legacy_clauses(&self) -> Vec<Clause> {
        let mut v = vec![];
        if !self.kinds.is_empty() {
            v.push(Clause::new(
                FilterField::Status,
                self.kinds.iter().map(|k| Val::Int(*k)).collect(),
            ));
        }
        if self.unassigned {
            v.push(Clause::new(FilterField::Assignee, vec![Val::Unset]));
        }
        if let Some(a) = self.assignee {
            v.push(Clause::new(FilterField::Assignee, vec![Val::Id(a)]));
        }
        if let Some(l) = self.label {
            v.push(Clause::new(FilterField::Label, vec![Val::Id(l)]));
        }
        if let Some(p) = self.priority {
            v.push(Clause::new(FilterField::Priority, vec![Val::Int(p)]));
        }
        if let Some(p) = self.project {
            v.push(Clause::new(FilterField::Project, vec![Val::Id(p)]));
        }
        if let Some(c) = self.cycle {
            v.push(Clause::new(FilterField::Cycle, vec![Val::Id(c)]));
        }
        if self.overdue {
            v.push(Clause::new(
                FilterField::Due,
                vec![Val::Text("overdue".into())],
            ));
        }
        if !self.text.is_empty() {
            v.push(Clause::new(
                FilterField::Title,
                vec![Val::Text(self.text.clone())],
            ));
        }
        v
    }
    /// Every active clause, legacy ones first.
    pub fn all_clauses(&self) -> Vec<Clause> {
        let mut v = self.legacy_clauses();
        v.extend(self.clauses.iter().cloned());
        v
    }
    /// Move the legacy fields into `clauses` (keeps `any`).
    pub fn migrate(&mut self) {
        if !self.legacy_empty() {
            let all = self.all_clauses();
            *self = Filter {
                clauses: all,
                any: self.any,
                groups: std::mem::take(&mut self.groups),
                ..Default::default()
            };
        }
    }
    pub fn prepared(&self) -> Filter {
        let mut f = self.clone();
        f.migrate();
        f
    }
    /// Is the status set exactly `kinds` (tab pills)?
    pub fn only_kinds(&self, kinds: &[i64]) -> bool {
        if self.groups.iter().any(|g| !g.is_empty()) {
            return false;
        }
        let all = self.all_clauses();
        let want: BTreeSet<i64> = kinds.iter().copied().collect();
        match all.as_slice() {
            [c] if c.field == FilterField::Status && c.op == Op::Is => {
                c.vals
                    .iter()
                    .filter_map(|v| if let Val::Int(i) = v { Some(*i) } else { None })
                    .collect::<BTreeSet<_>>()
                    == want
            }
            [] => false,
            _ => false,
        }
    }

    /// Whether the filter asks for issues waiting in triage, which are otherwise left out.
    pub fn asks_for_triage(&self) -> bool {
        self.has(&|c| c.field == FilterField::Triage && c.op == Op::Is && !c.vals.is_empty())
    }

    pub fn matches(&self, r: &Row, lookup: &Lookup, today: i64) -> bool {
        if !self.legacy_empty() {
            return self.prepared().matches(r, lookup, today);
        }
        // A group with nothing in it is not a condition (it would satisfy "any" by itself).
        let mut parts = self
            .clauses
            .iter()
            .map(|c| c.test(r, lookup, today))
            .chain(
                self.groups
                    .iter()
                    .filter(|g| !g.is_empty())
                    .map(|g| g.matches(r, lookup, today)),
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

    pub fn describe(&self, lookup: &Lookup) -> Vec<String> {
        let mut out: Vec<String> = self
            .all_clauses()
            .iter()
            .map(|c| c.describe(lookup))
            .collect();
        for g in self.groups.iter().filter(|g| !g.is_empty()) {
            let joined = g.describe(lookup).join(i18n::t(if g.any {
                i18n::MAC_DATA_OR
            } else {
                i18n::MAC_DATA_AND
            }));
            out.push(format!("({joined})"));
        }
        out
    }

    /// Saved views store the filter as compact JSON (old views have only the legacy keys).
    pub fn to_json(&self) -> String {
        self.value().to_string()
    }
    fn value(&self) -> serde_json::Value {
        serde_json::json!({
            "kinds": self.kinds, "assignee": self.assignee, "unassigned": self.unassigned, "label": self.label,
            "priority": self.priority, "project": self.project, "cycle": self.cycle, "overdue": self.overdue, "text": self.text,
            "clauses": self.clauses.iter().map(Clause::to_json).collect::<Vec<_>>(), "any": self.any,
            "groups": self.groups.iter().map(Filter::value).collect::<Vec<_>>(),
        })
    }
    pub fn from_json(s: &str) -> Filter {
        let v: serde_json::Value = serde_json::from_str(s).unwrap_or_default();
        Filter::from_value(&v, 0)
    }
    fn from_value(v: &serde_json::Value, depth: usize) -> Filter {
        let id = |k: &str| v[k].as_str().and_then(|x| Uuid::parse_str(x).ok());
        Filter {
            kinds: v["kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_i64())
                .collect(),
            assignee: id("assignee"),
            unassigned: v["unassigned"].as_bool().unwrap_or(false),
            label: id("label"),
            priority: v["priority"].as_i64(),
            project: id("project"),
            cycle: id("cycle"),
            overdue: v["overdue"].as_bool().unwrap_or(false),
            text: v["text"].as_str().unwrap_or("").to_string(),
            clauses: v["clauses"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Clause::from_json)
                .collect(),
            any: v["any"].as_bool().unwrap_or(false),
            groups: v["groups"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|_| depth < GROUP_DEPTH)
                .map(|g| Filter::from_value(g, depth + 1))
                .collect(),
        }
    }
}
