//! The issues of a query as a CSV file, with the desktop export's column names.
//!
//! Owns: `GET /api/web/workspaces/{ws}/export`.
use super::display::Display;
use super::present::{identifier, stored};
use super::select::{DAY_MS, ListParams, select};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{extract::Query, http::header, response::IntoResponse};
use model::csv::write_row;
use model::*;

/// Header row, in order.
const COLUMNS: [&str; 17] = [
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

/// Download the issues a query admits.
#[utoipa::path(get, path = "/workspaces/{ws}/export", operation_id = "exportIssues",
    params(("ws" = Uuid, Path), ListParams),
    responses((status = 200, body = String, content_type = "text/csv"), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
pub async fn export_issues(
    ws: Workspace,
    Query(params): Query<ListParams>,
) -> ApiResult<impl IntoResponse> {
    let display = Display::parse(params.display.as_deref());
    let selection = select(&ws, &params, &display, &[])?;
    let mut rows: Vec<&Row> = selection.issues.iter().map(|s| s.row).collect();
    rows.sort_by_cached_key(|r| {
        (
            identifier(&ws, r).split('-').next().map(str::to_string),
            r.int("number"),
        )
    });
    let mut out = String::new();
    write_row(&mut out, &COLUMNS);
    for issue in rows {
        write_row(&mut out, &cells(&ws, issue));
    }
    let headers = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
        (
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"issues.csv\"",
        ),
        (header::CACHE_CONTROL, "no-store"),
    ];
    Ok((headers, out))
}

fn cells(ws: &Workspace, issue: &Row) -> [String; COLUMNS.len()] {
    let linked =
        |model: ModelKind, field: &str| issue.id_field(field).and_then(|id| ws.row(model, id));
    let named = |model, field: &str| {
        linked(model, field).map_or_else(String::new, |r| r.str("name").to_string())
    };
    let person = |field: &str| {
        linked(ModelKind::User, field).map_or_else(String::new, |u| {
            let email = u.str("email");
            if email.is_empty() {
                u.str("name")
            } else {
                email
            }
            .to_string()
        })
    };
    let int = |field: &str| issue.get(field).and_then(Value::as_int);
    let labels: Vec<&str> = issue
        .ids("label_ids")
        .iter()
        .filter_map(|id| ws.row(ModelKind::Label, *id))
        .map(|l| l.str("name"))
        .collect();
    let cycle = linked(ModelKind::Cycle, "cycle_id");
    let description = stored(issue, "description");
    let priority = match issue.int("priority") {
        1 => "Urgent",
        2 => "High",
        3 => "Medium",
        4 => "Low",
        _ => "No priority",
    };
    [
        identifier(ws, issue),
        named(ModelKind::Team, "team_id"),
        issue.str("title").to_string(),
        if description.is_empty() {
            String::new()
        } else {
            richtext::to_plain(description)
        },
        named(ModelKind::WorkflowState, "state_id"),
        int("estimate").map_or_else(String::new, |e| e.to_string()),
        priority.to_string(),
        named(ModelKind::Project, "project_id"),
        person("creator_id"),
        person("assignee_id"),
        labels.join(", "),
        cycle.map_or_else(String::new, |c| c.int("number").to_string()),
        cycle.map_or_else(String::new, |c| c.str("name").to_string()),
        instant(issue.int("created_at")),
        int("due_date").map_or_else(String::new, iso_date),
        linked(ModelKind::Issue, "parent_id").map_or_else(String::new, |p| identifier(ws, p)),
        int("archived_at").map_or_else(String::new, instant),
    ]
}

/// `2025-06-16`.
fn iso_date(day: i64) -> String {
    let (y, m, d) = model::civil_date(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `2025-06-16T12:00:00.000Z`.
fn instant(ms: i64) -> String {
    let (day, rest) = (ms.div_euclid(DAY_MS), ms.rem_euclid(DAY_MS));
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        iso_date(day),
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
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
