//! The queries of `password`.
//!
//! Owns: the SQL of `account_passwords`, and ending the sessions a password opened.
//! Not allowed: routes, rules.
use sqlx::PgPool;
use uuid::Uuid;

pub(super) async fn is_set(pg: &PgPool, account: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM account_passwords WHERE account_id = $1)")
        .bind(account)
        .fetch_one(pg)
        .await
}

pub(super) async fn email(pg: &PgPool, account: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT email FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_one(pg)
        .await
}

/// The account of an address and its password hash, when it has one.
pub(super) async fn by_email(pg: &PgPool, email: &str) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "SELECT a.id, p.hash FROM accounts a
         JOIN account_passwords p ON p.account_id = a.id WHERE a.email = $1",
    )
    .bind(email)
    .fetch_optional(pg)
    .await
}

/// Keep `hash`, and end the sessions the password before it opened, but `session`.
pub(super) async fn put(pg: &PgPool, account: Uuid, session: Uuid, hash: &str) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    sqlx::query(
        "INSERT INTO account_passwords (account_id, hash) VALUES ($1, $2)
         ON CONFLICT (account_id) DO UPDATE SET hash = EXCLUDED.hash, changed_at = now()",
    )
    .bind(account)
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query(END_SESSIONS)
        .bind(account)
        .bind(session)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// Answers whether there was one.
pub(super) async fn remove(pg: &PgPool, account: Uuid, session: Uuid) -> sqlx::Result<bool> {
    let mut tx = pg.begin().await?;
    let found = sqlx::query("DELETE FROM account_passwords WHERE account_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query(END_SESSIONS)
        .bind(account)
        .bind(session)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(found.rows_affected() > 0)
}

const END_SESSIONS: &str =
    "DELETE FROM api_tokens WHERE account_id = $1 AND auth_method = 'password' AND id <> $2";
