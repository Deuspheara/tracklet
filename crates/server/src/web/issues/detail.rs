//! `GET issues/{id}`: everything the issue page shows.
//!
//! Owns: the detail handler and `detail`, which writes answer with too.
use super::dto::*;
use super::present::{self, Presenter, link};
use super::{comments, history};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::journal;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct IssuePath {
    /// An id or an identifier such as `ENG-12`.
    pub issue: String,
}

/// One issue with its description, comments, history and links.
#[utoipa::path(get, path = "/workspaces/{ws}/issues/{issue}", operation_id = "getIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    responses((status = 200, body = IssueDetail), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn get_issue(ws: Workspace, Path(p): Path<IssuePath>) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?;
    Ok(Json(detail(&ws, issue).await))
}

pub async fn detail(ws: &Workspace, issue: &Row) -> IssueDetail {
    let presenter = Presenter::new(ws);
    let parent = issue
        .id_field("parent_id")
        .and_then(|id| ws.row(ModelKind::Issue, id))
        .map(|p| link(ws, p));
    let mut activity = history::of_issue(ws, issue.id);
    let creator = issue.id_field("creator_id").unwrap_or_default();
    let mut rows: Vec<(Uuid, Uuid)> = activity.iter().map(|a| (a.id, a.actor_id)).collect();
    rows.push((issue.id, creator));
    // A write answers with this too: a signature that cannot be read is left out, not an error.
    let mut signed = journal::signatures(ws, &rows)
        .await
        .inspect_err(|e| tracing::warn!("signatures of an issue: {e}"))
        .unwrap_or_default();
    for change in &mut activity {
        change.signature = signed.remove(&change.id);
    }
    IssueDetail {
        created_signature: signed.remove(&issue.id),
        issue: presenter.summary(issue),
        description: present::description(issue),
        parent,
        children: children(ws, &presenter, issue.id),
        relations: relations(ws, issue.id),
        reactions: comments::reactions(ws, issue.id, None),
        comments: comments::of_issue(ws, issue.id),
        activity,
        attachments: attachments(ws, issue.id),
        code_links: code_links(ws, issue.id),
        branches: branches(ws, issue.id),
        checkpoints: checkpoints(ws, issue.id),
        description_versions: super::description_versions::of_issue(ws, issue.id),
        subscription: super::subscription::of_issue(ws, issue),
        deleted: present::is_deleted(ws, issue.id),
    }
}

fn children(ws: &Workspace, presenter: &Presenter, parent: Uuid) -> Vec<IssueSummary> {
    let mut rows: Vec<&Row> = ws
        .rows_of(ModelKind::Issue, "parent_id", parent)
        .filter(|r| !present::is_deleted(ws, r.id))
        .collect();
    rows.sort_by(|a, b| a.str("sort_key").cmp(b.str("sort_key")));
    rows.into_iter().map(|r| presenter.summary(r)).collect()
}

/// The relations of `issue` as read from its side.
fn relations(ws: &Workspace, issue: Uuid) -> Vec<Relation> {
    let mut found: Vec<Relation> = super::relations::touching(ws, issue)
        .filter_map(|r| {
            let (from, to) = (r.id_field("issue_id")?, r.id_field("related_issue_id")?);
            let (kind, other) = match (from == issue, to == issue, r.int("kind")) {
                (true, _, RELATION_BLOCKS) => (RelationKind::Blocks, to),
                (_, true, RELATION_BLOCKS) => (RelationKind::BlockedBy, from),
                (true, _, RELATION_RELATED) => (RelationKind::Related, to),
                (_, true, RELATION_RELATED) => (RelationKind::Related, from),
                (true, _, RELATION_DUPLICATE) => (RelationKind::DuplicateOf, to),
                (_, true, RELATION_DUPLICATE) => (RelationKind::DuplicatedBy, from),
                _ => return None,
            };
            let other = ws
                .row(ModelKind::Issue, other)
                .filter(|o| !present::is_deleted(ws, o.id))?;
            Some(Relation {
                id: r.id,
                kind,
                issue: link(ws, other),
            })
        })
        .collect();
    found.sort_by(|a, b| a.issue.identifier.cmp(&b.issue.identifier));
    found
}

fn attachments(ws: &Workspace, issue: Uuid) -> Vec<IssueAttachment> {
    let mut found: Vec<IssueAttachment> = ws
        .rows_of(ModelKind::Attachment, "issue_id", issue)
        .map(|r| IssueAttachment {
            id: r.id,
            filename: r.str("filename").to_string(),
            size: r.int("size"),
            content_type: r.str("content_type").to_string(),
            created_at: r.int("created_at"),
        })
        .collect();
    found.sort_by_key(|a| (a.created_at, a.id));
    found
}

/// Where people work on `issue`, oldest first, with each branch's chip.
fn branches(ws: &Workspace, issue: Uuid) -> Vec<IssueBranch> {
    let mut links: Vec<&Row> = ws.rows_of(ModelKind::GitLink, "issue_id", issue).collect();
    links.extend(ws.rows_of(ModelKind::ExternalLink, "issue_id", issue));
    let mut rows: Vec<&Row> = ws
        .rows_of(ModelKind::IssueWorkspace, "issue_id", issue)
        .collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    rows.into_iter()
        .map(|w| {
            let (chip, link) = workspace_chip(w, &links);
            IssueBranch {
                id: w.id,
                branch: w.str("branch").to_string(),
                repo: w.str("repo").to_string(),
                status: w.int("status"),
                chip: chip.code().to_string(),
                chip_label: chip.label().to_string(),
                link_url: link.map(|l| l.str("url").to_string()),
                user_id: w.id_field("user_id").unwrap_or_default(),
                updated_at: w.int("updated_at"),
            }
        })
        .collect()
}

/// Where people stand on `issue`, latest first.
fn checkpoints(ws: &Workspace, issue: Uuid) -> Vec<IssueCheckpointNote> {
    let mut rows: Vec<&Row> = ws
        .rows_of(ModelKind::IssueCheckpoint, "issue_id", issue)
        .collect();
    rows.sort_by_key(|r| (std::cmp::Reverse(r.int("updated_at")), r.id));
    rows.into_iter()
        .map(|c| {
            let text = |f: &str| c.str(f).to_string();
            IssueCheckpointNote {
                id: c.id,
                step: text("step"),
                next: text("next"),
                tests: text("tests"),
                not_verified: text("not_verified"),
                pr_url: text("pr_url"),
                capture_url: text("capture_url"),
                user_id: c.id_field("user_id").unwrap_or_default(),
                updated_at: c.int("updated_at"),
            }
        })
        .collect()
}

/// GitHub's links and other products' (GitLab's), oldest first.
fn code_links(ws: &Workspace, issue: Uuid) -> Vec<CodeLink> {
    let mut rows: Vec<&Row> = ws.rows_of(ModelKind::GitLink, "issue_id", issue).collect();
    rows.extend(ws.rows_of(ModelKind::ExternalLink, "issue_id", issue));
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    rows.into_iter()
        .map(|r| CodeLink {
            provider: match r.model {
                ModelKind::GitLink => "github".to_string(),
                _ => r.str("provider").to_string(),
            },
            id: r.id,
            kind: r.int("kind"),
            state: r.int("state"),
            repo: r.str("repo").to_string(),
            number: r.int("number"),
            title: r.str("title").to_string(),
            reference: r.str("reference").to_string(),
            url: r.str("url").to_string(),
        })
        .collect()
}
