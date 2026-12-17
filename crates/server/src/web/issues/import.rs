//! Filing the rows of a CSV file as issues of a team. A dry run first says what each column
//! feeds and what cannot be read; nothing is written until asked.
//!
//! Statuses, people and projects are matched by name (people also by address); labels that do
//! not exist are made. Cells that match nothing are left empty and reported.
//! Owns: `POST /api/web/workspaces/{ws}/import`.
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::rich;
use crate::web::workspace::Workspace;
use axum::Json;
use model::csv::{self, Table};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// Largest request: a file of 4 MB, escaped as JSON.
pub const BODY_MAX: usize = 6 * 1024 * 1024;
/// Most rows filed at once.
const ROWS_MAX: usize = 2000;
/// Operations sent to the engine together.
const BATCH: usize = 100;
/// Most problems reported.
const PROBLEMS_MAX: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Title,
    Description,
    Status,
    Priority,
    Estimate,
    Assignee,
    Labels,
    Project,
    DueDate,
}

impl Column {
    const ALL: [Column; 9] = [
        Column::Title,
        Column::Description,
        Column::Status,
        Column::Priority,
        Column::Estimate,
        Column::Assignee,
        Column::Labels,
        Column::Project,
        Column::DueDate,
    ];

    /// Header names recognised, Linear's first.
    fn names(self) -> &'static [&'static str] {
        match self {
            Column::Title => &["title", "name", "summary", "issue title"],
            Column::Description => &["description", "body", "details"],
            Column::Status => &["status", "state"],
            Column::Priority => &["priority"],
            Column::Estimate => &["estimate", "points", "story points"],
            Column::Assignee => &["assignee", "assignee email", "assigned to", "owner"],
            Column::Labels => &["labels", "label", "tags"],
            Column::Project => &["project", "project name"],
            Column::DueDate => &["due date", "due", "duedate"],
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct ImportRequest {
    pub team_id: Uuid,
    /// The file's text.
    pub csv: String,
    /// What each column feeds, in the file's order; worked out from the headers when absent.
    pub columns: Option<Vec<Option<Column>>>,
    /// Report only.
    pub dry_run: bool,
}

#[derive(Serialize, ToSchema)]
pub struct Problem {
    /// The data row, counted from 1.
    pub row: usize,
    pub message: String,
}

#[derive(Serialize, ToSchema)]
pub struct ImportReport {
    pub headers: Vec<String>,
    pub columns: Vec<Option<Column>>,
    /// Rows in the file.
    pub rows: usize,
    /// Rows that can be filed: those with a title.
    pub ready: usize,
    /// The first titles, to see that the right column was taken.
    pub preview: Vec<String>,
    /// Cells that could not be read; the first fifty.
    pub problems: Vec<Problem>,
    /// Labels that will be, or were, made.
    pub new_labels: Vec<String>,
    /// The issues filed; empty for a dry run.
    pub created: Vec<Uuid>,
}

/// File the rows of a CSV file as issues.
#[utoipa::path(post, path = "/workspaces/{ws}/import", operation_id = "importIssues",
    params(("ws" = Uuid, Path)),
    request_body = ImportRequest,
    responses((status = 200, body = ImportReport), (status = 400, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn import_issues(
    mut ws: Workspace,
    Json(b): Json<ImportRequest>,
) -> ApiResult<Json<ImportReport>> {
    ws.row(ModelKind::Team, b.team_id)
        .ok_or_else(|| ApiError::not_found("team not found"))?;
    let table = csv::parse(&b.csv).map_err(|e| ApiError::bad(e.to_string()))?;
    if table.rows.len() > ROWS_MAX {
        return Err(ApiError::bad(format!(
            "at most {ROWS_MAX} rows at once; split the file"
        )));
    }
    let columns = match b.columns {
        Some(columns) if columns.len() == table.headers.len() => columns,
        Some(_) => return Err(ApiError::bad("say what each column feeds")),
        None => guess(&table.headers),
    };
    if !columns.contains(&Some(Column::Title)) {
        // Nothing can be filed, but the person can say which column holds titles.
        return Ok(Json(ImportReport {
            rows: table.rows.len(),
            headers: table.headers,
            columns,
            ready: 0,
            preview: vec![],
            problems: vec![],
            new_labels: vec![],
            created: vec![],
        }));
    }
    let plan = plan(&ws, b.team_id, &table, &columns)?;
    let mut report = ImportReport {
        rows: table.rows.len(),
        headers: table.headers,
        columns,
        ready: plan.issues.len(),
        preview: plan
            .issues
            .iter()
            .take(5)
            .map(|i| i.title.clone())
            .collect(),
        problems: plan.problems,
        new_labels: plan.labels.iter().map(|l| l.name.clone()).collect(),
        created: vec![],
    };
    if !b.dry_run {
        let mut ops: Vec<Op> = plan.labels.iter().map(|l| insert(l, l.id)).collect();
        for issue in &plan.issues {
            ops.push(insert(issue, issue.id));
            report.created.push(issue.id);
        }
        // A file can be a forge's export. Marked before they are written, so that no run can
        // read one unmarked.
        for &id in &report.created {
            crate::outside::mark(ws.state(), ws.id(), id).await?;
        }
        for batch in ops.chunks(BATCH) {
            ws.write(batch.to_vec()).await?;
        }
    }
    Ok(Json(report))
}

fn insert<E: Entity>(row: &E, id: Uuid) -> Op {
    Op::Insert {
        model: E::META.kind,
        id,
        fields: row.to_fields(),
    }
}

/// Each header's column, the first header claiming it.
fn guess(headers: &[String]) -> Vec<Option<Column>> {
    let mut taken: Vec<Column> = vec![];
    headers
        .iter()
        .map(|header| {
            let name = header.trim().to_lowercase();
            let found = Column::ALL
                .into_iter()
                .find(|c| c.names().contains(&name.as_str()) && !taken.contains(c))?;
            taken.push(found);
            Some(found)
        })
        .collect()
}

struct Plan {
    issues: Vec<Issue>,
    /// Labels to make first.
    labels: Vec<Label>,
    problems: Vec<Problem>,
}

/// The rows of a team and of the workspace that cells are matched with, by lower-case name.
fn by_name<'a>(rows: impl Iterator<Item = &'a Row>) -> HashMap<String, Uuid> {
    rows.map(|r| (r.str("name").to_lowercase(), r.id)).collect()
}

fn plan(ws: &Workspace, team: Uuid, table: &Table, columns: &[Option<Column>]) -> ApiResult<Plan> {
    let states = by_name(ws.rows_of(ModelKind::WorkflowState, "team_id", team));
    let default_state = ws
        .rows_of(ModelKind::WorkflowState, "team_id", team)
        .min_by_key(|s| (s.int("kind") != STATE_TODO, s.str("position")))
        .map(|s| s.id)
        .ok_or_else(|| ApiError::bad("team has no workflow states"))?;
    let mut people = by_name(ws.rows(ModelKind::User));
    people.extend(
        ws.rows(ModelKind::User)
            .filter(|u| !u.str("email").is_empty())
            .map(|u| (u.str("email").to_lowercase(), u.id)),
    );
    let projects = by_name(ws.rows(ModelKind::Project));
    let mut labels = by_name(
        ws.rows(ModelKind::Label)
            .filter(|l| l.id_field("team_id").is_none_or(|t| t == team)),
    );
    let now = ws.now_ms();
    let mut plan = Plan {
        issues: vec![],
        labels: vec![],
        problems: vec![],
    };
    for (index, row) in table.rows.iter().enumerate() {
        let cell = |column: Column| {
            let at = columns.iter().position(|c| *c == Some(column))?;
            let text = csv::unguard(row.get(at)?).trim();
            (!text.is_empty()).then_some(text)
        };
        let mut problem = |message: String| {
            if plan.problems.len() < PROBLEMS_MAX {
                plan.problems.push(Problem {
                    row: index + 1,
                    message,
                });
            }
        };
        let title: String = csv::clean_line(cell(Column::Title).unwrap_or_default())
            .chars()
            .take(MAX_TITLE)
            .collect();
        if title.is_empty() {
            problem("no title: left out".into());
            continue;
        }
        // The id a cell names, or a note that it names nothing.
        let mut found = |column: Column, what: &str, among: &HashMap<String, Uuid>| {
            let text = cell(column)?;
            let id = among.get(&text.to_lowercase()).copied();
            if id.is_none() {
                problem(format!("unknown {what} “{text}”"));
            }
            id
        };
        let state_id = found(Column::Status, "status", &states).unwrap_or(default_state);
        let assignee_id = found(Column::Assignee, "person", &people);
        let project_id = found(Column::Project, "project", &projects);
        let priority = cell(Column::Priority).map_or(0, |text| {
            csv::priority(text).unwrap_or_else(|| {
                problem(format!("unknown priority “{text}”"));
                0
            })
        });
        let estimate = cell(Column::Estimate).and_then(|text| {
            let value = csv::estimate(text);
            if value.is_none() {
                problem(format!("unreadable estimate “{text}”"));
            }
            value
        });
        let due_date = cell(Column::DueDate).and_then(|text| {
            let day = text.get(..10).and_then(model::iso_day);
            if day.is_none() {
                problem(format!("dates are read as 2026-03-31, not “{text}”"));
            }
            day
        });
        let mut label_ids = vec![];
        for name in cell(Column::Labels).unwrap_or_default().split(',') {
            let name = csv::clean_line(name);
            if name.is_empty() {
                continue;
            }
            let id = *labels.entry(name.to_lowercase()).or_insert_with(|| {
                let id = Uuid::now_v7();
                plan.labels.push(Label {
                    id,
                    team_id: Some(team),
                    name: name.clone(),
                    color: "#95a2b3".into(),
                });
                id
            });
            if !label_ids.contains(&id) {
                label_ids.push(id);
            }
        }
        let description = csv::clean_text(cell(Column::Description).unwrap_or_default());
        plan.issues.push(Issue {
            id: Uuid::now_v7(),
            team_id: team,
            // Assigned by the engine.
            number: 0,
            title,
            description: LoroBytes(rich::snapshot(&rich::from_markdown(&description))?),
            state_id,
            priority,
            assignee_id,
            delegate_agent_id: None,
            label_ids,
            estimate,
            due_date,
            parent_id: None,
            project_id,
            cycle_id: None,
            // Placed once every row is read.
            sort_key: String::new(),
            creator_id: ws.user_id(),
            created_at: now,
            archived_at: None,
        });
    }
    place(ws, team, &mut plan.issues);
    Ok(plan)
}

/// The imported issues stand before the team's others, in the file's order: each is placed
/// before the one that follows it, from the last row up.
fn place(ws: &Workspace, team: Uuid, issues: &mut [Issue]) {
    let mut first = ws
        .rows_of(ModelKind::Issue, "team_id", team)
        .map(|r| r.str("sort_key"))
        .min()
        .map(str::to_string);
    for issue in issues.iter_mut().rev() {
        issue.sort_key = fracindex::between(None, first.as_deref());
        first = Some(issue.sort_key.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_are_recognised_once() {
        let headers = ["ID", "Title", "Name", "Due Date"].map(String::from);
        assert_eq!(
            guess(&headers),
            [None, Some(Column::Title), None, Some(Column::DueDate)]
        );
    }
}
