//! The kept versions of an issue's description (TRK-209), each with what changed from the one
//! before: read from the synced `IssueDescriptionVersion` rows (markdown, written by the server).
//!
//! Owns: `DescVersion`, `description_versions`.
//! Entry points: the issue's activity and its version dialog (`screens::issue_detail`).
//! Not allowed: writes (versions are the server's; only an admin may delete one).
use model::text_diff::{counts, line_diff};
use model::*;
use sync_client::Pool;
use uuid::Uuid;

/// One version, after the one before it.
#[derive(Clone, Debug, PartialEq)]
pub struct DescVersion {
    pub id: Uuid,
    pub author: Uuid,
    /// When the stretch of edits ended.
    pub at: i64,
    /// The text before (the previous version's, empty for the first) and after.
    pub old: String,
    pub new: String,
    pub added: usize,
    pub removed: usize,
}

/// The versions of `issue`'s description that are an edit, oldest first. The oldest row is left
/// out when it has nothing before it to compare with: the text the issue was created with (its
/// creator's, at its creation), or, once older ones were pruned, a text whose start is gone.
pub fn description_versions(pool: &Pool, issue: Uuid) -> Vec<DescVersion> {
    let mut rows: Vec<&Row> = pool
        .by_index(ModelKind::IssueDescriptionVersion, "issue_id", issue)
        .collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    let original = rows.first().is_some_and(|first| {
        rows.len() >= DESCRIPTION_VERSIONS_KEPT
            || pool.get(ModelKind::Issue, issue).is_some_and(|i| {
                i.id_field("creator_id") == first.id_field("author_id")
                    && first.int("created_at") <= i.int("created_at")
            })
    });
    let mut out = vec![];
    let mut before = String::new();
    for (i, r) in rows.into_iter().enumerate() {
        let text = r.str("text").to_string();
        if i > 0 || !original {
            let (added, removed) = counts(&line_diff(&before, &text));
            out.push(DescVersion {
                id: r.id,
                author: r.id_field("author_id").unwrap_or_default(),
                at: r.int("updated_at"),
                old: before,
                new: text.clone(),
                added,
                removed,
            });
        }
        before = text;
    }
    out
}
