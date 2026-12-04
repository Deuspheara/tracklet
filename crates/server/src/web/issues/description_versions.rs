//! The history of an issue's description on the issue page (TRK-209): the versions listed in the
//! detail, and one version with what changed, as hunks the browser and phone apps draw.
//!
//! Owns: `of_issue`, the `getDescriptionVersion` handler. Depends on: `api_description` (order,
//! counts, lookup), `model::text_diff`.
use super::dto::*;
use super::history::actor_name;
use super::present;
use crate::api_description::{counts_of, find_version, ordered};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use serde::Deserialize;
use uuid::Uuid;

fn versions(ws: &Workspace, issue: Uuid) -> Vec<&Row> {
    ordered(ws.rows_of(ModelKind::IssueDescriptionVersion, "issue_id", issue))
}

fn entry(ws: &Workspace, rows: &[&Row], at: usize) -> DescriptionVersion {
    let row = rows[at];
    let author_id = row.id_field("author_id").unwrap_or_default();
    let (added, removed) = counts_of(rows, at);
    DescriptionVersion {
        id: row.id,
        number: at + 1,
        author_id,
        author_name: actor_name(ws, author_id),
        created_at: row.int("created_at"),
        updated_at: row.int("updated_at"),
        added,
        removed,
    }
}

/// Newest first.
pub fn of_issue(ws: &Workspace, issue: Uuid) -> Vec<DescriptionVersion> {
    let rows = versions(ws, issue);
    (0..rows.len())
        .rev()
        .map(|at| entry(ws, &rows, at))
        .collect()
}

#[derive(Deserialize)]
pub struct VersionPath {
    pub issue: String,
    /// The version's id, its number, or `latest`.
    pub version: String,
}

/// One version of the description, with what changed from the version before.
#[utoipa::path(get, path = "/workspaces/{ws}/issues/{issue}/description-versions/{version}",
    operation_id = "getDescriptionVersion",
    params(("ws" = Uuid, Path), ("issue" = String, Path), ("version" = String, Path)),
    responses((status = 200, body = DescriptionVersionDetail), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn get_description_version(
    ws: Workspace,
    Path(p): Path<VersionPath>,
) -> ApiResult<Json<DescriptionVersionDetail>> {
    let issue = present::find(&ws, &p.issue)?;
    let rows = versions(&ws, issue.id);
    let at = find_version(&rows, &p.version)
        .ok_or_else(|| ApiError::not_found("no such version of the description"))?;
    let before = at.checked_sub(1).map_or("", |b| rows[b].str("text"));
    let text = rows[at].str("text");
    let hunks = text_diff::hunks(before, text, 3)
        .into_iter()
        .map(|h| DiffHunk {
            old_start: h.old_start,
            old_lines: h.old_lines,
            new_start: h.new_start,
            new_lines: h.new_lines,
            lines: h
                .lines
                .into_iter()
                .map(|l| DiffLine {
                    change: match l.change {
                        text_diff::Change::Kept => "kept",
                        text_diff::Change::Added => "added",
                        text_diff::Change::Removed => "removed",
                    }
                    .into(),
                    text: l.text,
                })
                .collect(),
        })
        .collect();
    Ok(Json(DescriptionVersionDetail {
        version: entry(&ws, &rows, at),
        text: text.to_string(),
        hunks,
    }))
}
