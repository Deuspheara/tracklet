//! The query behind the list of sessions.
//!
//! Owns: the SQL of `devices` (`api_tokens`, read only). Not allowed: routes.
use sqlx::PgPool;
use uuid::Uuid;

pub(super) struct Session {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) created_at: i64,
    pub(super) used_at: Option<i64>,
}

/// The sessions of `account` that have not ended, the latest used first.
pub(super) async fn sessions(pg: &PgPool, account: Uuid) -> sqlx::Result<Vec<Session>> {
    sqlx::query_as!(
        Session,
        r#"SELECT id, name,
               (extract(epoch FROM created_at) * 1000)::bigint AS "created_at!",
               (extract(epoch FROM last_used_at) * 1000)::bigint AS used_at
           FROM api_tokens
           WHERE account_id = $1 AND kind = 'session' AND (expires_at IS NULL OR expires_at > now())
           ORDER BY COALESCE(last_used_at, created_at) DESC"#,
        account
    )
    .fetch_all(pg)
    .await
}
