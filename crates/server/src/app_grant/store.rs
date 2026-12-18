//! The rows of `app_grants`, and the session one of them opens.
use sqlx::PgPool;
use uuid::Uuid;

/// Keep a code, instead of any the session asked for before.
pub(super) async fn put(
    pg: &PgPool,
    session: Uuid,
    code_hash: Vec<u8>,
    challenge: &str,
    seconds: f64,
) -> sqlx::Result<()> {
    sqlx::query(
        "WITH old AS (DELETE FROM app_grants WHERE session_id = $1)
         INSERT INTO app_grants (session_id, code_hash, challenge, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
    )
    .bind(session)
    .bind(code_hash)
    .bind(challenge)
    .bind(seconds)
    .execute(pg)
    .await?;
    Ok(())
}

/// Spend a code: the session that asked for it and the app's challenge, once and in time.
pub(super) async fn take(pg: &PgPool, code_hash: Vec<u8>) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "DELETE FROM app_grants WHERE code_hash = $1 AND expires_at > now()
         RETURNING session_id, challenge",
    )
    .bind(code_hash)
    .fetch_optional(pg)
    .await
}

pub(super) async fn account_of(pg: &PgPool, session: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT account_id FROM api_tokens WHERE id = $1 AND kind = 'session'")
        .bind(session)
        .fetch_optional(pg)
        .await
}

/// A new 90 day session of the same person, shown the same way and at the same time as `from`:
/// their email, or nothing when `from` has ended.
pub(super) async fn open_like(
    pg: &PgPool,
    from: Uuid,
    token_hash: Vec<u8>,
    name: &str,
    workspace: Option<Uuid>,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "WITH opened AS (
             INSERT INTO api_tokens (token_hash, account_id, kind, scopes, name, expires_at, workspace_id, auth_method, authed_at, credential_id)
             SELECT $2, account_id, kind, scopes, $3, now() + interval '90 days', $4, auth_method, authed_at, credential_id
             FROM api_tokens
             WHERE id = $1 AND kind = 'session' AND (expires_at IS NULL OR expires_at > now())
             RETURNING account_id)
         SELECT a.email FROM accounts a JOIN opened o ON o.account_id = a.id",
    )
    .bind(from)
    .bind(token_hash)
    .bind(name)
    .bind(workspace)
    .fetch_optional(pg)
    .await
}

pub(super) async fn delete_expired(pg: &PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app_grants WHERE expires_at <= now()")
        .execute(pg)
        .await?;
    Ok(())
}
