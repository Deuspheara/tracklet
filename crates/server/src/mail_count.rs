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
    Security,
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
            Kind::Security => "security",
        }
    }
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
