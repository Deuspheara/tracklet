//! The queries of `passkeys`.
//!
//! Owns: the SQL of `credentials` and `auth_challenges`, and what `api_tokens` says about them.
//! Not allowed: routes, rules.
use crate::auth::BROWSER_SESSION;
use serde_json::Value as J;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
pub(super) struct Key {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) created_at: i64,
    pub(super) used_at: Option<i64>,
}

pub(super) async fn keys(pg: &PgPool, account: Uuid, kind: &str) -> sqlx::Result<Vec<Key>> {
    sqlx::query_as(
        "SELECT id, name, (extract(epoch FROM created_at) * 1000)::bigint AS created_at,
                (extract(epoch FROM last_used_at) * 1000)::bigint AS used_at
         FROM credentials WHERE account_id = $1 AND kind = $2 ORDER BY created_at",
    )
    .bind(account)
    .bind(kind)
    .fetch_all(pg)
    .await
}

/// The library's record of every key of `account` of this kind.
pub(super) async fn records(pg: &PgPool, account: Uuid, kind: &str) -> sqlx::Result<Vec<J>> {
    sqlx::query_scalar("SELECT data FROM credentials WHERE account_id = $1 AND kind = $2")
        .bind(account)
        .bind(kind)
        .fetch_all(pg)
        .await
}

pub(super) struct NewKey<'a> {
    pub(super) account: Uuid,
    pub(super) kind: &'a str,
    pub(super) credential_id: &'a [u8],
    pub(super) data: J,
    pub(super) name: &'a str,
}

/// The new key's id, or nothing when this credential is already registered.
pub(super) async fn insert_key(pg: &PgPool, key: NewKey<'_>) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO credentials (id, account_id, kind, credential_id, data, name)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (credential_id) DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(key.account)
    .bind(key.kind)
    .bind(key.credential_id)
    .bind(key.data)
    .bind(key.name)
    .fetch_optional(pg)
    .await
}

/// The key that `credential_id` names, when it is one of `account` of this kind.
pub(super) async fn find(
    pg: &PgPool,
    account: Uuid,
    kind: &str,
    credential_id: &[u8],
) -> sqlx::Result<Option<(Uuid, J)>> {
    sqlx::query_as(
        "SELECT id, data FROM credentials
         WHERE account_id = $1 AND kind = $2 AND credential_id = $3",
    )
    .bind(account)
    .bind(kind)
    .bind(credential_id)
    .fetch_optional(pg)
    .await
}

pub(super) async fn used(pg: &PgPool, key: Uuid, data: J) -> sqlx::Result<()> {
    sqlx::query("UPDATE credentials SET data = $2, last_used_at = now() WHERE id = $1")
        .bind(key)
        .bind(data)
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) async fn rename(
    pg: &PgPool,
    account: Uuid,
    key: Uuid,
    name: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE credentials SET name = $3 WHERE id = $2 AND account_id = $1 AND kind = 'passkey'",
    )
    .bind(account)
    .bind(key)
    .bind(name)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Delete a passkey: false when `account` has no such one. The database ends its sessions.
pub(super) async fn delete(pg: &PgPool, account: Uuid, key: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "DELETE FROM credentials WHERE id = $2 AND account_id = $1 AND kind = 'passkey'",
    )
    .bind(account)
    .bind(key)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// The sessions opened by `key`.
pub(super) async fn sessions_of(pg: &PgPool, key: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM api_tokens WHERE credential_id = $1")
        .bind(key)
        .fetch_all(pg)
        .await
}

pub(super) async fn put_challenge(
    pg: &PgPool,
    account: Option<Uuid>,
    purpose: &str,
    state: J,
    seconds: f64,
) -> sqlx::Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO auth_challenges (id, account_id, purpose, state, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))",
    )
    .bind(id)
    .bind(account)
    .bind(purpose)
    .bind(state)
    .bind(seconds)
    .execute(pg)
    .await?;
    Ok(id)
}

/// Spend a challenge: what was stored, once, and only before it expires.
pub(super) async fn take_challenge(
    pg: &PgPool,
    id: Uuid,
    purpose: &str,
) -> sqlx::Result<Option<(Option<Uuid>, J)>> {
    sqlx::query_as(
        "DELETE FROM auth_challenges WHERE id = $1 AND purpose = $2 AND expires_at > now()
         RETURNING account_id, state",
    )
    .bind(id)
    .bind(purpose)
    .fetch_optional(pg)
    .await
}

/// Whether the person of this session showed who they are within `seconds`, by something they
/// did: a restore key answers on its own and does not count.
pub(super) async fn proved_within(pg: &PgPool, session: Uuid, seconds: f64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM api_tokens WHERE id = $1 AND auth_method NOT IN ('restore', 'password')
             AND authed_at > now() - make_interval(secs => $2))",
    )
    .bind(session)
    .bind(seconds)
    .fetch_one(pg)
    .await
}

pub(super) async fn email(pg: &PgPool, account: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT email FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_one(pg)
        .await
}

/// Whether an installed app signed in to this session within `seconds`.
pub(super) async fn app_signed_in_within(
    pg: &PgPool,
    session: Uuid,
    seconds: f64,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM api_tokens WHERE id = $1 AND kind = 'session'
             AND name <> $3 AND authed_at > now() - make_interval(secs => $2))",
    )
    .bind(session)
    .bind(seconds)
    .bind(BROWSER_SESSION)
    .fetch_one(pg)
    .await
}

/// Make `key` the restore key of `session`, descended from whatever passkey the session is. The
/// one it replaces goes, unless another session still has it.
pub(super) async fn take_over(
    pg: &PgPool,
    account: Uuid,
    session: Uuid,
    key: Uuid,
) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    let before: Option<Uuid> = sqlx::query_scalar(
        "SELECT restore_key_id FROM api_tokens WHERE id = $1 AND account_id = $2 FOR UPDATE",
    )
    .bind(session)
    .bind(account)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE credentials SET origin_id = (SELECT credential_id FROM api_tokens WHERE id = $2)
         WHERE id = $1",
    )
    .bind(key)
    .bind(session)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE api_tokens SET restore_key_id = $2 WHERE id = $1")
        .bind(session)
        .bind(key)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM credentials WHERE id = $1 AND kind = 'restore'
             AND NOT EXISTS(SELECT 1 FROM api_tokens WHERE restore_key_id = $1)",
    )
    .bind(before)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Keep only the `most` most recently made or used keys of this kind.
pub(super) async fn keep_latest(
    pg: &PgPool,
    account: Uuid,
    kind: &str,
    most: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM credentials WHERE id IN (
             SELECT id FROM credentials WHERE account_id = $1 AND kind = $2
             ORDER BY coalesce(last_used_at, created_at) DESC, id DESC OFFSET $3)",
    )
    .bind(account)
    .bind(kind)
    .bind(most)
    .execute(pg)
    .await?;
    Ok(())
}

/// The passkey a restore key descends from.
pub(super) async fn origin(pg: &PgPool, key: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT origin_id FROM credentials WHERE id = $1")
        .bind(key)
        .fetch_one(pg)
        .await
}

/// Delete the questions past their time and the restore keys unused for `seconds`.
pub(super) async fn delete_expired(pg: &PgPool, seconds: f64) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM credentials WHERE kind = 'restore'
             AND coalesce(last_used_at, created_at) < now() - make_interval(secs => $1)",
    )
    .bind(seconds)
    .execute(pg)
    .await?;
    sqlx::query("DELETE FROM auth_challenges WHERE expires_at <= now()")
        .execute(pg)
        .await?;
    Ok(())
}
