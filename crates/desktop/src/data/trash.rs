//! Deleted issues: an archived issue with an `IssueTrash` mark, restorable for `TRASH_DAYS` days
//! and listed only on its team's archive page.
//! Owns: `is_trashed`, `live_issue`, `days_left`. Entry points: every place that shows an issue
//! reached through another (relations, sub-issues, search, notifications, export).
use model::*;
use sync_client::Pool;
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;

pub fn is_trashed(pool: &Pool, issue: Uuid) -> bool {
    pool.get(ModelKind::IssueTrash, issue_trash_id(issue))
        .is_some()
}

/// The issue `id`, unless it was deleted.
pub fn live_issue(pool: &Pool, id: Uuid) -> Option<&Row> {
    pool.get(ModelKind::Issue, id)
        .filter(|_| !is_trashed(pool, id))
}

/// Whole days (at least one) until an issue deleted at `deleted_at` is gone for good.
pub fn days_left(deleted_at: i64, now: i64) -> i64 {
    let left = deleted_at + TRASH_DAYS * DAY_MS - now;
    (left.max(0) + DAY_MS - 1).div_euclid(DAY_MS).max(1)
}
