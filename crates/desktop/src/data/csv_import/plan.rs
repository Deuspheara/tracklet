//! The dry run: from a table and a column mapping to the issues and labels an import would
//! create, with everything it would have to leave out said in plain words.
//!
//! Owns: `Plan`, `PlannedIssue`, `LabelRef`, `ParentRef`, `Note`, `plan`.
//! Invariant: `Plan::issues` lists a parent before its children, and every planned value passes
//! the model's validation (titles bounded, descriptions below the rich-text limit).
//! Not allowed: I/O, gpui, mutations.
use super::values::{clean_line, clean_text, estimate, instant, priority};
use super::{ImportContext, ImportField};
use crate::data::{Table, unguard};
use crate::i18n;
use model::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// Longest description imported, in characters (its stored form stays well under the limit).
pub const MAX_DESCRIPTION: usize = 100_000;
/// Most labels on one imported issue.
const MAX_LABELS: usize = 50;
/// Most new labels one import creates.
const MAX_NEW_LABELS: usize = 500;
/// Values quoted in a note.
const EXAMPLES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelRef {
    Existing(Uuid),
    /// Index into `Plan::new_labels`.
    New(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParentRef {
    /// Index into `Plan::issues`.
    Planned(usize),
    Existing(Uuid),
}

#[derive(Clone, Debug)]
pub struct PlannedIssue {
    pub title: String,
    /// Rich-text bytes (empty = none).
    pub description: Vec<u8>,
    pub state: Uuid,
    pub priority: i64,
    pub estimate: Option<i64>,
    pub assignee: Option<Uuid>,
    pub labels: Vec<LabelRef>,
    pub project: Option<Uuid>,
    pub due: Option<i64>,
    pub created: Option<i64>,
    pub parent: Option<ParentRef>,
}

/// Something that will not be imported as written.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub what: &'static str,
    pub count: usize,
    /// A few of the values concerned.
    pub examples: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub issues: Vec<PlannedIssue>,
    pub new_labels: Vec<String>,
    /// Rows left out: spreadsheet row and why.
    pub skipped: Vec<(usize, &'static str)>,
    pub notes: Vec<Note>,
}

#[derive(Default)]
struct Notes(BTreeMap<&'static str, (usize, Vec<String>)>);

impl Notes {
    fn add(&mut self, what: &'static str, example: &str) {
        let (count, examples) = self.0.entry(what).or_default();
        *count += 1;
        let short: String = clean_line(example).chars().take(40).collect();
        if !short.is_empty() && examples.len() < EXAMPLES && !examples.contains(&short) {
            examples.push(short);
        }
    }
}

/// Lookups by lower-cased name, built once per plan.
struct Index {
    states: HashMap<String, Uuid>,
    users: HashMap<String, Option<Uuid>>,
    labels: HashMap<String, Uuid>,
    projects: HashMap<String, Uuid>,
}

impl Index {
    fn new(ctx: &ImportContext) -> Index {
        let mut users: HashMap<String, Option<Uuid>> = HashMap::new();
        for (id, name, _) in &ctx.users {
            // A name two people share names neither.
            users
                .entry(name.to_lowercase())
                .and_modify(|u| *u = None)
                .or_insert(Some(*id));
        }
        for (id, _, email) in ctx.users.iter().filter(|u| !u.2.is_empty()) {
            users.insert(email.to_lowercase(), Some(*id));
        }
        let first = |pairs: Vec<(String, Uuid)>| {
            let mut m = HashMap::new();
            for (name, id) in pairs {
                m.entry(name).or_insert(id);
            }
            m
        };
        let lower = |v: &[(Uuid, String)]| {
            v.iter()
                .map(|(id, n)| (n.to_lowercase(), *id))
                .collect::<Vec<_>>()
        };
        Index {
            states: first(
                ctx.states
                    .iter()
                    .map(|(id, n, _)| (n.to_lowercase(), *id))
                    .collect(),
            ),
            users,
            labels: first(lower(&ctx.labels)),
            projects: first(lower(&ctx.projects)),
        }
    }
}

/// The status named `value`, or the first of the kind the usual words stand for.
fn state_of(ctx: &ImportContext, index: &Index, value: &str) -> Option<Uuid> {
    let name = value.to_lowercase();
    if let Some(id) = index.states.get(&name) {
        return Some(*id);
    }
    let kind = match name.as_str() {
        "backlog" | "triage" => STATE_BACKLOG,
        "todo" | "to do" | "unstarted" | "open" => STATE_TODO,
        "in progress" | "started" | "doing" | "in review" => STATE_STARTED,
        "done" | "completed" | "closed" | "resolved" => STATE_DONE,
        "canceled" | "cancelled" | "duplicate" | "won't fix" => STATE_CANCELED,
        _ => return None,
    };
    ctx.states.iter().find(|s| s.2 == kind).map(|s| s.0)
}

/// Dry run of importing `table` with `mapping` (one entry per column).
pub fn plan(
    table: &Table,
    mapping: &[Option<ImportField>],
    ctx: &ImportContext,
    create_labels: bool,
) -> Plan {
    let index = Index::new(ctx);
    let mut out = Plan::default();
    let mut notes = Notes::default();
    let mut new_labels: HashMap<String, usize> = HashMap::new();
    // Source id (upper case) -> planned issue, and each planned issue's parent cell.
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut parents: Vec<String> = vec![];
    let column = |f: ImportField| mapping.iter().position(|m| *m == Some(f));
    let columns: HashMap<u8, usize> = ImportField::ALL
        .iter()
        .filter_map(|f| Some((*f as u8, column(*f)?)))
        .collect();
    for (n, row) in table.rows.iter().enumerate() {
        let at = n + 2;
        let cell = |f: ImportField| {
            let found = columns.get(&(f as u8)).and_then(|i| row.get(*i));
            found.map_or("", |c| unguard(c).trim_matches(' '))
        };
        let mut title = clean_line(cell(ImportField::Title));
        if title.is_empty() {
            out.skipped.push((at, i18n::t(i18n::MAC_IMPORT_NO_TITLE)));
            continue;
        }
        if title.chars().count() > MAX_TITLE {
            notes.add(
                i18n::t(i18n::MAC_IMPORT_TITLES_SHORTENED_TO500_CHARACTERS),
                &title,
            );
            title = title.chars().take(MAX_TITLE).collect();
        }
        let mut text = clean_text(cell(ImportField::Description));
        if text.chars().count() > MAX_DESCRIPTION {
            notes.add(i18n::t(i18n::MAC_IMPORT_DESCRIPTIONS_SHORTENED), &title);
            text = text.chars().take(MAX_DESCRIPTION).collect();
        }
        let description = if text.trim().is_empty() {
            vec![]
        } else {
            model::markdown::from_markdown(&text)
        };
        let status = clean_line(cell(ImportField::Status));
        let state = match state_of(ctx, &index, &status) {
            Some(s) => s,
            None => {
                if !status.is_empty() {
                    notes.add(
                        i18n::t(i18n::MAC_IMPORT_UNKNOWN_STATUSES_BECOME_THE_TEAM_S),
                        &status,
                    );
                }
                ctx.default_state
            }
        };
        let raw = cell(ImportField::Priority);
        let priority = priority(raw).unwrap_or_else(|| {
            notes.add(i18n::t(i18n::MAC_IMPORT_UNKNOWN_PRIORITIES), raw);
            0
        });
        let raw = cell(ImportField::Estimate).trim();
        let estimate = (!raw.is_empty())
            .then(|| {
                let value = estimate(raw);
                if value.is_none() {
                    notes.add(
                        i18n::t(i18n::MAC_IMPORT_UNREADABLE_ESTIMATES_ARE_LEFT_EMPTY),
                        raw,
                    );
                }
                value
            })
            .flatten();
        let who = clean_line(cell(ImportField::Assignee));
        let assignee = index.users.get(&who.to_lowercase()).copied().flatten();
        if assignee.is_none() && !who.is_empty() {
            notes.add(
                i18n::t(i18n::MAC_IMPORT_UNKNOWN_ASSIGNEES_ARE_LEFT_UNASSIGNED),
                &who,
            );
        }
        let mut labels: Vec<LabelRef> = vec![];
        for name in cell(ImportField::Labels).split(',') {
            let name: String = clean_line(name).chars().take(MAX_NAME).collect();
            if name.is_empty() {
                continue;
            }
            let key = name.to_lowercase();
            let found = match index.labels.get(&key) {
                Some(id) => LabelRef::Existing(*id),
                None if !create_labels => {
                    notes.add(
                        i18n::t(i18n::MAC_IMPORT_LABELS_THAT_DO_NOT_EXIST_ARE),
                        &name,
                    );
                    continue;
                }
                None => match new_labels.get(&key) {
                    Some(i) => LabelRef::New(*i),
                    None if out.new_labels.len() < MAX_NEW_LABELS => {
                        new_labels.insert(key, out.new_labels.len());
                        out.new_labels.push(name);
                        LabelRef::New(out.new_labels.len() - 1)
                    }
                    None => {
                        notes.add(
                            i18n::t(i18n::MAC_IMPORT_ONLY500_NEW_LABELS_ARE_CREATED),
                            &name,
                        );
                        continue;
                    }
                },
            };
            if !labels.contains(&found) && labels.len() < MAX_LABELS {
                labels.push(found);
            }
        }
        let name = clean_line(cell(ImportField::Project));
        let project = index.projects.get(&name.to_lowercase()).copied();
        if project.is_none() && !name.is_empty() {
            notes.add(
                i18n::t(i18n::MAC_IMPORT_PROJECTS_THAT_DO_NOT_EXIST_ARE),
                &name,
            );
        }
        let mut date = |f: ImportField, what: &'static str| {
            let raw = cell(f).trim();
            if raw.is_empty() {
                return None;
            }
            let read = instant(raw);
            if read.is_none() {
                notes.add(what, raw);
            }
            read
        };
        let due = date(
            ImportField::DueDate,
            i18n::t(i18n::MAC_IMPORT_UNREADABLE_DUE_DATES_ARE_LEFT_EMPTY),
        )
        .map(|d| d.1);
        let created = date(
            ImportField::Created,
            i18n::t(i18n::MAC_IMPORT_UNREADABLE_CREATION_DATES_BECOME_NOW),
        )
        .map(|d| d.0);
        let source = clean_line(cell(ImportField::Id)).to_uppercase();
        if !source.is_empty() {
            ids.entry(source).or_insert(out.issues.len());
        }
        parents.push(clean_line(cell(ImportField::Parent)));
        out.issues.push(PlannedIssue {
            title,
            description,
            state,
            priority,
            estimate,
            assignee,
            labels,
            project,
            due,
            created,
            parent: None,
        });
    }
    for (i, parent) in parents.iter().enumerate() {
        if parent.is_empty() {
            continue;
        }
        let key = parent.to_uppercase();
        out.issues[i].parent = match (ids.get(&key), ctx.existing.get(&key)) {
            (Some(p), _) if *p != i => Some(ParentRef::Planned(*p)),
            (None, Some(id)) => Some(ParentRef::Existing(*id)),
            _ => {
                notes.add(
                    i18n::t(i18n::MAC_IMPORT_PARENTS_THAT_CANNOT_BE_FOUND_ARE),
                    parent,
                );
                None
            }
        };
    }
    if table.truncated_cells > 0 {
        for _ in 0..table.truncated_cells {
            notes.add(i18n::t(i18n::MAC_IMPORT_VERY_LONG_CELLS_WERE_CUT), "");
        }
    }
    out.issues = parents_first(std::mem::take(&mut out.issues), &mut notes);
    // Labels nobody ends up using are not created (their rows may all have been skipped).
    out.notes = notes
        .0
        .into_iter()
        .map(|(what, (count, examples))| Note {
            what,
            count,
            examples,
        })
        .collect();
    out
}

/// Reorder so that every parent comes before its children; links forming a loop are dropped.
fn parents_first(mut issues: Vec<PlannedIssue>, notes: &mut Notes) -> Vec<PlannedIssue> {
    let n = issues.len();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut placed = vec![false; n];
    for start in 0..n {
        // Walk up to the first ancestor already placed, then place the chain top down.
        let mut chain = vec![];
        let mut seen = HashSet::new();
        let mut at = start;
        while !placed[at] && seen.insert(at) {
            chain.push(at);
            match issues[at].parent {
                Some(ParentRef::Planned(p)) if seen.contains(&p) => {
                    notes.add("Parent links forming a loop are dropped", &issues[at].title);
                    issues[at].parent = None;
                    break;
                }
                Some(ParentRef::Planned(p)) => at = p,
                _ => break,
            }
        }
        for i in chain.into_iter().rev() {
            placed[i] = true;
            order.push(i);
        }
    }
    let mut moved_to = vec![0; n];
    for (new, old) in order.iter().enumerate() {
        moved_to[*old] = new;
    }
    let mut slots: Vec<Option<PlannedIssue>> = issues.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|old| {
            let mut issue = slots[old].take()?;
            if let Some(ParentRef::Planned(p)) = issue.parent {
                issue.parent = Some(ParentRef::Planned(moved_to[p]));
            }
            Some(issue)
        })
        .collect()
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
