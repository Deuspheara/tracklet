//! Whether the reader follows an issue (TRK-194), for the issue page.
//!
//! Owns: `of_issue`. The same rule as the Subscribed list (`select::follows`): the reader's own
//! choice (`IssueSubscription`), else whether they made the issue, have it, spoke in it or were
//! told about it.
use super::dto::IssueFollowing;
use crate::web::workspace::Workspace;
use model::*;

pub fn of_issue(ws: &Workspace, issue: &Row) -> IssueFollowing {
    let me = ws.user_id();
    let chosen = ws
        .row(
            ModelKind::IssueSubscription,
            issue_subscription_id(me, issue.id),
        )
        .and_then(|r| r.get("subscribed"))
        .map(|v| v == &Value::Bool(true));
    let implicit = || {
        issue.id_field("creator_id") == Some(me)
            || issue.id_field("assignee_id") == Some(me)
            || ws
                .rows_of(ModelKind::Comment, "issue_id", issue.id)
                .any(|c| c.id_field("author_id") == Some(me))
            || ws
                .rows_of(ModelKind::Notification, "user_id", me)
                .any(|n| n.id_field("issue_id") == Some(issue.id))
    };
    IssueFollowing {
        subscribed: chosen.unwrap_or_else(implicit),
        explicit: chosen.is_some(),
    }
}
