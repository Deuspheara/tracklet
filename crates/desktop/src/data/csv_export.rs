//! Issues as a CSV file, under the column names the CSV import recognises first.
//!
//! Owns: `COLUMNS`, `iso_date`, `ExportData`, `ExportData::{collect, to_csv}`.
//! `collect` reads the pool (UI thread, cheap clones); `to_csv` does the formatting and may run
//! in the background.
//! Not allowed: I/O, mutations.
use super::{Lookup, priority_name, write_row};
use crate::app::date_parse::civil_from_days;
use model::*;
use std::collections::HashMap;
use std::sync::Arc;
use sync_client::Pool;
use uuid::Uuid;

/// Header row, in order.
pub const COLUMNS: [&str; 17] = [
    "ID",
    "Team",
    "Title",
    "Description",
    "Status",
    "Estimate",
    "Priority",
    "Project",
    "Creator",
    "Assignee",
    "Labels",
    "Cycle Number",
    "Cycle Name",
    "Created",
    "Due Date",
    "Parent issue",
    "Archived",
];

/// Everything the file needs, detached from the pool.
pub struct ExportData {
    pub issues: Vec<Row>,
    lookup: Arc<Lookup>,
    projects: HashMap<Uuid, String>,
    parents: HashMap<Uuid, String>,
}

/// `2025-06-16`.
pub fn iso_date(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `2025-06-16T12:00:00.000Z`.
fn instant(ms: i64) -> String {
    let (day, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        iso_date(day),
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

impl ExportData {
    /// The issues `ids` (in that order; unknown ones are skipped).
    pub fn collect(pool: &Pool, lookup: Arc<Lookup>, ids: &[Uuid]) -> ExportData {
        let issues: Vec<Row> = ids
            .iter()
            .filter_map(|id| pool.get(ModelKind::Issue, *id).cloned())
            .collect();
        let parents = issues
            .iter()
            .filter_map(|r| r.id_field("parent_id"))
            .filter_map(|p| {
                let parent = pool.get(ModelKind::Issue, p)?;
                Some((p, lookup.identifier(parent)))
            })
            .collect();
        // Archived projects are not in the lookup but still name their issues.
        let projects = pool
            .all(ModelKind::Project)
            .map(|r| (r.id, r.str("name").to_string()))
            .collect();
        ExportData {
            issues,
            lookup,
            projects,
            parents,
        }
    }

    /// The file's text.
    pub fn to_csv(&self) -> String {
        let l = &self.lookup;
        let mut out = String::new();
        write_row(&mut out, &COLUMNS);
        for r in &self.issues {
            let team = r.id_field("team_id").and_then(|t| l.team(t));
            let person = |field: &str| {
                let user = r.id_field(field).and_then(|u| l.users.get(&u));
                user.map_or(String::new(), |u| {
                    if u.email.is_empty() {
                        u.name.clone()
                    } else {
                        u.email.clone()
                    }
                })
            };
            let labels: Vec<&str> = r
                .ids("label_ids")
                .iter()
                .filter_map(|id| l.labels.get(id))
                .map(|x| x.name.as_str())
                .collect();
            let cycle = r
                .id_field("cycle_id")
                .and_then(|c| l.cycles.iter().find(|x| x.id == c));
            let int = |field: &str| r.get(field).and_then(Value::as_int);
            let text = |field: &str, from: &HashMap<Uuid, String>| {
                r.id_field(field)
                    .and_then(|id| from.get(&id))
                    .cloned()
                    .unwrap_or_default()
            };
            let cells: [String; COLUMNS.len()] = [
                l.identifier(r),
                team.map_or(String::new(), |t| t.name.clone()),
                r.str("title").to_string(),
                match r.get("description") {
                    Some(Value::Bytes(b)) if !b.is_empty() => richtext::to_plain(b),
                    _ => String::new(),
                },
                r.id_field("state_id")
                    .and_then(|s| l.states.get(&s))
                    .map_or(String::new(), |s| s.name.clone()),
                int("estimate").map_or(String::new(), |e| e.to_string()),
                priority_name(r.int("priority")).to_string(),
                text("project_id", &self.projects),
                person("creator_id"),
                person("assignee_id"),
                labels.join(", "),
                cycle.map_or(String::new(), |c| c.number.to_string()),
                cycle.map_or(String::new(), |c| c.name.clone()),
                instant(r.int("created_at")),
                int("due_date").map_or(String::new(), iso_date),
                text("parent_id", &self.parents),
                int("archived_at").map_or(String::new(), instant),
            ];
            write_row(&mut out, &cells);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_iso() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(instant(1_750_075_200_123), "2025-06-16T12:00:00.123Z");
    }
}
