//! Whether someone else has worked on an issue since a point, which forbids taking a change back.
//!
//! Owns: `by_others`, `created_then_touched`. Reads every row, whoever the reader blocked: a
//! hidden comment is work all the same.
//! Not allowed: writing.
use crate::web::cache::{Key, Snapshot};
use model::*;
use uuid::Uuid;

/// Whether anyone but `by` changed, commented or added to `issue` from `since` on.
pub(super) fn by_others(rows: &Snapshot, issue: Uuid, by: Uuid, since: i64) -> bool {
    let someone = |model: ModelKind, maker: &str, at: &str| {
        rows.matching(model, "issue_id", Key::Id(issue))
            .any(|e| e.row.id_field(maker) != Some(by) && e.row.int(at) >= since)
    };
    someone(ModelKind::IssueHistory, "actor_id", "created_at")
        || someone(ModelKind::Comment, "author_id", "created_at")
        || someone(ModelKind::Attachment, "creator_id", "created_at")
        || someone(
            ModelKind::IssueDescriptionVersion,
            "author_id",
            "updated_at",
        )
        || rows
            .matching(ModelKind::Issue, "parent_id", Key::Id(issue))
            .any(|e| e.row.id_field("creator_id") != Some(by) && e.row.int("created_at") >= since)
}

/// Whether the new issue `issue` has since had someone else's work: then it is not thrown away.
/// A relation does not say who made it, so any counts.
pub(super) fn created_then_touched(rows: &Snapshot, issue: &Row) -> bool {
    let by = issue.id_field("creator_id").unwrap_or_default();
    by_others(rows, issue.id, by, issue.int("created_at"))
        || ["issue_id", "related_issue_id"].into_iter().any(|field| {
            rows.matching(ModelKind::IssueRelation, field, Key::Id(issue.id))
                .next()
                .is_some()
        })
}
