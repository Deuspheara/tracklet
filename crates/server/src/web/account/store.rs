//! The queries behind what deleting an account would take.
//!
//! Owns: the SQL of `account` (read only). Not allowed: routes, or deleting (`erase`).
use super::Goes;
use sqlx::PgPool;
use uuid::Uuid;

pub(super) async fn kind(pg: &PgPool, account: Uuid) -> sqlx::Result<Option<i16>> {
    sqlx::query_scalar!("SELECT kind FROM accounts WHERE id = $1", account)
        .fetch_optional(pg)
        .await
}

/// What goes beside the workspaces' rows.
pub(super) async fn goes(pg: &PgPool, account: Uuid) -> sqlx::Result<Goes> {
    sqlx::query_as!(
        Goes,
        r#"SELECT
             (SELECT count(*) FROM api_tokens WHERE account_id = $1 AND kind = 'session') AS "sessions!",
             (SELECT count(*) FROM push_devices WHERE account_id = $1) AS "devices!",
             (SELECT count(*) FROM api_tokens WHERE account_id = $1 AND kind = 'personal') AS "api_keys!",
             (SELECT count(*) FROM oauth_grants WHERE account_id = $1) AS "connected_apps!""#,
        account
    )
    .fetch_one(pg)
    .await
}
