//! Runs nobody is in front of: an event started them, or one before them in their chat, and
//! the model still has that event's text. They are given no tool that removes.
//!
//! Owns: `started`. Table: reads `ai_runs.by_event`.
//! Not allowed: deciding any other call (that is the gate).
use uuid::Uuid;

/// Whether an event started this run, or an earlier one of its chat.
pub(super) async fn started(pg: &sqlx::PgPool, run: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(
             SELECT 1 FROM ai_runs this
             JOIN ai_runs r ON coalesce(r.chat, r.id) = coalesce(this.chat, this.id)
             WHERE this.id = $1 AND r.by_event) AS "found!""#,
        run
    )
    .fetch_one(pg)
    .await
}
