//! The queries of `second_factor`.
//!
//! Owns: the SQL of `account_totp`, `recovery_codes` and `second_factor_tickets`.
//! Not allowed: routes, rules.
use crate::vault::Sealed;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
pub(super) struct Totp {
    pub(super) key_version: i32,
    pub(super) nonce: Vec<u8>,
    pub(super) sealed: Vec<u8>,
    pub(super) confirmed: bool,
}

pub(super) async fn totp(pg: &PgPool, account: Uuid) -> sqlx::Result<Option<Totp>> {
    sqlx::query_as(
        "SELECT key_version, nonce, sealed, confirmed_at IS NOT NULL AS confirmed
         FROM account_totp WHERE account_id = $1",
    )
    .bind(account)
    .fetch_optional(pg)
    .await
}

pub(super) async fn enabled(pg: &PgPool, account: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM account_totp WHERE account_id = $1 AND confirmed_at IS NOT NULL)",
    )
    .bind(account)
    .fetch_one(pg)
    .await
}

/// Keep a secret not yet confirmed; false when the account already has a confirmed one.
pub(super) async fn put_pending(pg: &PgPool, account: Uuid, s: Sealed) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "INSERT INTO account_totp (account_id, key_version, nonce, sealed) VALUES ($1, $2, $3, $4)
         ON CONFLICT (account_id) DO UPDATE SET key_version = $2, nonce = $3, sealed = $4,
             last_step = NULL, created_at = now()
         WHERE account_totp.confirmed_at IS NULL",
    )
    .bind(account)
    .bind(s.version)
    .bind(s.nonce)
    .bind(s.sealed)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Accept the code of `step`: false when it, or a later one, was accepted already.
pub(super) async fn use_step(pg: &PgPool, account: Uuid, step: i64) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE account_totp SET last_step = $2
         WHERE account_id = $1 AND (last_step IS NULL OR last_step < $2)",
    )
    .bind(account)
    .bind(step)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Turn the second step on (if it is not) and replace the recovery codes.
pub(super) async fn confirm(pg: &PgPool, account: Uuid, codes: &[Vec<u8>]) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    sqlx::query(
        "UPDATE account_totp SET confirmed_at = coalesce(confirmed_at, now()) WHERE account_id = $1",
    )
    .bind(account)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM recovery_codes WHERE account_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO recovery_codes (account_id, code_hash) SELECT $1, unnest($2::bytea[])",
    )
    .bind(account)
    .bind(codes)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

pub(super) async fn use_recovery(pg: &PgPool, account: Uuid, hash: Vec<u8>) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE recovery_codes SET used_at = now()
         WHERE account_id = $1 AND code_hash = $2 AND used_at IS NULL",
    )
    .bind(account)
    .bind(hash)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn codes_left(pg: &PgPool, account: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM recovery_codes WHERE account_id = $1 AND used_at IS NULL",
    )
    .bind(account)
    .fetch_one(pg)
    .await
}

/// Turn the second step off; false when the account had none.
pub(super) async fn remove(pg: &PgPool, account: Uuid) -> sqlx::Result<bool> {
    let mut tx = pg.begin().await?;
    let done = sqlx::query("DELETE FROM account_totp WHERE account_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    for table in [
        "DELETE FROM recovery_codes WHERE account_id = $1",
        "DELETE FROM second_factor_tickets WHERE account_id = $1",
    ] {
        sqlx::query(table).bind(account).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn put_ticket(
    pg: &PgPool,
    hash: Vec<u8>,
    account: Uuid,
    seconds: f64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO second_factor_tickets (token_hash, account_id, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3))",
    )
    .bind(hash)
    .bind(account)
    .bind(seconds)
    .execute(pg)
    .await?;
    Ok(())
}

/// Count a try on a ticket still open: whose it is, or nothing once it is spent.
pub(super) async fn try_ticket(pg: &PgPool, hash: &[u8], most: i16) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "UPDATE second_factor_tickets SET attempts = attempts + 1
         WHERE token_hash = $1 AND expires_at > now() AND attempts < $2 RETURNING account_id",
    )
    .bind(hash)
    .bind(most)
    .fetch_optional(pg)
    .await
}

/// Spend a ticket; false when another request just did.
pub(super) async fn spend_ticket(pg: &PgPool, hash: &[u8]) -> sqlx::Result<bool> {
    let done = sqlx::query("DELETE FROM second_factor_tickets WHERE token_hash = $1")
        .bind(hash)
        .execute(pg)
        .await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn delete_expired(pg: &PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM second_factor_tickets WHERE expires_at < now()")
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) async fn email(pg: &PgPool, account: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT email FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_one(pg)
        .await
}

pub(super) async fn account_of(pg: &PgPool, email: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1 AND kind = 0")
        .bind(email)
        .fetch_optional(pg)
        .await
}

/// Secrets sealed under another key than `version`.
pub(super) async fn sealed_under_older(
    pg: &PgPool,
    version: i32,
) -> sqlx::Result<Vec<(Uuid, i32, Vec<u8>, Vec<u8>)>> {
    sqlx::query_as(
        "SELECT account_id, key_version, nonce, sealed FROM account_totp WHERE key_version <> $1",
    )
    .bind(version)
    .fetch_all(pg)
    .await
}

/// Seal again, unless the secret changed meanwhile.
pub(super) async fn reseal(
    pg: &PgPool,
    account: Uuid,
    before: &[u8],
    s: Sealed,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE account_totp SET key_version = $3, nonce = $4, sealed = $5
         WHERE account_id = $1 AND sealed = $2",
    )
    .bind(account)
    .bind(before)
    .bind(s.version)
    .bind(s.nonce)
    .bind(s.sealed)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() == 1)
}
