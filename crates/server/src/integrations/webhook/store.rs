//! What receiving a delivery reads and writes.
//!
//! Owns: the queries. Tables: `connections`, `connector_events`, `connector_tokens` (read).
//! Not allowed: deciding what a delivery means.
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// Connection `id`, when it is a live one of `provider`.
pub(super) async fn live(pg: &PgPool, id: Uuid, provider: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM connections WHERE id = $1 AND provider = $2 AND revoked_at IS NULL",
        id,
        provider
    )
    .fetch_optional(pg)
    .await
}

/// The connection of `provider` to its installation `external_id`.
pub(super) async fn of_installation(
    pg: &PgPool,
    provider: &str,
    external_id: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM connections WHERE provider = $1 AND external_id = $2",
        provider,
        external_id
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn holds_tokens(pg: &PgPool, connection: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM connector_tokens WHERE connection_id = $1)")
        .bind(connection)
        .fetch_one(pg)
        .await
}

/// A signed delivery arrived for `connection`.
pub(super) async fn signed(tx: &mut PgConnection, connection: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE connections SET signed_at = now() WHERE id = $1",
        connection
    )
    .execute(tx)
    .await?;
    Ok(())
}

pub(super) async fn set_revoked(
    tx: &mut PgConnection,
    connection: Uuid,
    revoked: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE connections SET revoked_at = CASE WHEN $2 THEN now() END WHERE id = $1",
        connection,
        revoked
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Keep a delivery to apply; `false` when this one is already kept.
pub(super) async fn keep(
    tx: &mut PgConnection,
    connection: Uuid,
    hash: &[u8],
    kind: &str,
    body: &[u8],
) -> sqlx::Result<bool> {
    let stored = sqlx::query!(
        "INSERT INTO connector_events (connection_id, body_hash, kind, body)
                 VALUES ($1, $2, $3, $4) ON CONFLICT (connection_id, body_hash) DO NOTHING",
        connection,
        hash,
        kind,
        body
    )
    .execute(tx)
    .await?;
    Ok(stored.rows_affected() != 0)
}
