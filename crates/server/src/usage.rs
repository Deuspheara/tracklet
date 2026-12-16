//! The month's use of a workspace, read from the tables that already hold it: mails sent
//! (`mail_counts`), agent changes done (`ai_tool_calls`) and agent approvals waiting
//! (`ai_approvals`). One statement; nothing is written.
//! Owns: `month`.
use sqlx::PgPool;
use uuid::Uuid;

pub struct Month {
    /// `2026-12`, in UTC.
    pub period: String,
    pub mails: i64,
    pub actions: i64,
    pub pending: i64,
}

/// The counts of the current month. `admin` sees every waiting approval, anyone else their own.
pub async fn month(pg: &PgPool, ws: Uuid, admin: bool, account: Uuid) -> sqlx::Result<Month> {
    let (period, mails, actions, pending): (String, i64, i64, i64) = sqlx::query_as(
        "SELECT to_char(now() AT TIME ZONE 'utc', 'YYYY-MM'),
                COALESCE((SELECT sum(sent) FROM mail_counts
                           WHERE workspace_id = $1
                             AND day >= date_trunc('month', now() AT TIME ZONE 'utc')::date), 0)::bigint,
                (SELECT count(*) FROM ai_tool_calls
                  WHERE workspace_id = $1 AND status IN ('done', 'undone')
                    AND created_at >= date_trunc('month', now() AT TIME ZONE 'utc') AT TIME ZONE 'utc'),
                (SELECT count(*) FROM ai_approvals
                  WHERE workspace_id = $1 AND status = 'pending'
                    AND ($2 OR requested_for = $3))",
    )
    .bind(ws)
    .bind(admin)
    .bind(account)
    .fetch_one(pg)
    .await?;
    Ok(Month {
        period,
        mails,
        actions,
        pending,
    })
}
