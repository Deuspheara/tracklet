//! A count of the mails sent, per workspace, kind and day. It only counts: what is sent, and
//! when, does not depend on it, and a failure to count is logged and goes no further.
use sqlx::PgPool;
use uuid::Uuid;

/// What a mail was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    SignIn,
    Erase,
    Invitation,
    Notification,
    Operator,
    Report,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::SignIn => "sign_in",
            Kind::Erase => "erase",
            Kind::Invitation => "invitation",
            Kind::Notification => "notification",
            Kind::Operator => "operator",
            Kind::Report => "report",
        }
    }
}

/// The operator's view of the last `days` days (UTC, today included): one line for each day, kind
/// and workspace, then the total for each kind. No address and no person's name.
pub async fn report(pg: &PgPool, days: i32) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT c.day::text, c.kind, COALESCE(w.slug, CASE WHEN c.workspace_id = $2 \
         THEN '(no workspace)' ELSE '(deleted workspace)' END), c.sent \
         FROM mail_counts c LEFT JOIN workspaces_index w ON w.workspace_id = c.workspace_id \
         WHERE c.day > (now() AT TIME ZONE 'utc')::date - $1 ORDER BY 1, 2, 3",
    )
    .bind(days)
    .bind(Uuid::nil())
    .fetch_all(pg)
    .await?;
    let mut kinds = std::collections::BTreeMap::new();
    let mut lines = vec![format!("Mails sent, last {days} days (UTC)")];
    for (day, kind, workspace, sent) in rows {
        lines.push(format!("{day}\t{kind}\t{workspace}\t{sent}"));
        *kinds.entry(kind).or_insert(0) += sent;
    }
    let total: i64 = kinds.values().sum();
    lines.extend(kinds.iter().map(|(k, n)| format!("total\t{k}\t{n}")));
    lines.push(format!("total\tall\t{total}"));
    Ok(lines)
}

/// Count one sent mail. `workspace` is `None` for a mail that belongs to no workspace.
pub async fn record(pg: &PgPool, workspace: Option<Uuid>, kind: Kind) {
    let done = sqlx::query(
        "INSERT INTO mail_counts (workspace_id, kind, sent) VALUES ($1, $2, 1) \
         ON CONFLICT (workspace_id, kind, day) DO UPDATE SET sent = mail_counts.sent + 1",
    )
    .bind(workspace.unwrap_or_else(Uuid::nil))
    .bind(kind.as_str())
    .execute(pg)
    .await;
    if let Err(e) = done {
        tracing::warn!(error = %e, kind = kind.as_str(), "a sent mail could not be counted");
    }
}
