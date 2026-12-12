//! Every query of the connection settings and the connect flow.
//!
//! Owns: the rows of `connections` and `connect_states` as these routes read and write them.
//! Not allowed: deciding what may be done, calling a provider, or answering HTTP.
use serde_json::Value as J;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// One connection as its settings page shows it. Times are in milliseconds.
pub(super) struct ConnectionRow {
    pub id: Uuid,
    pub account: String,
    pub problem: Option<String>,
    pub revoked: bool,
    pub now: i64,
    pub created: i64,
    pub signed: Option<i64>,
    pub unannounced: Option<i64>,
    pub degraded: Option<i64>,
    pub changed: Option<i64>,
    pub synced: Option<i64>,
    pub next: Option<i64>,
    pub tokens: bool,
    pub repositories: Vec<String>,
    pub skipped: J,
}

pub(super) async fn connections(
    pg: &PgPool,
    ws: Uuid,
    provider: &str,
    skipped_shown: i64,
) -> sqlx::Result<Vec<ConnectionRow>> {
    sqlx::query_as!(
        ConnectionRow,
        r#"SELECT id, account, problem,
                  revoked_at IS NOT NULL AS "revoked!",
                  (extract(epoch FROM now()) * 1000)::bigint AS "now!",
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM signed_at) * 1000)::bigint AS "signed?",
                  (extract(epoch FROM unannounced_at) * 1000)::bigint AS "unannounced?",
                  (extract(epoch FROM degraded_at) * 1000)::bigint AS "degraded?",
                  (extract(epoch FROM changed_at) * 1000)::bigint AS "changed?",
                  (extract(epoch FROM synced_at) * 1000)::bigint AS "synced?",
                  (extract(epoch FROM next_sync_at) * 1000)::bigint AS "next?",
                  EXISTS (SELECT 1 FROM connector_tokens t WHERE t.connection_id = c.id) AS "tokens!",
                  ARRAY(SELECT stream FROM connection_streams s
                        WHERE s.connection_id = c.id ORDER BY stream) AS "repositories!",
                  (SELECT coalesce(jsonb_agg(d ORDER BY d.at DESC, d.id DESC), '[]'::jsonb)
                   FROM (SELECT l.id, l.what, l.problem,
                                (extract(epoch FROM l.created_at) * 1000)::bigint AS at
                         FROM sync_dead_letters l WHERE l.connection_id = c.id
                         ORDER BY l.created_at DESC, l.id DESC
                         LIMIT $3) d) AS "skipped!"
           FROM connections c
           WHERE workspace_id = $1 AND provider = $2
           ORDER BY created_at"#,
        ws,
        provider,
        skipped_shown
    )
    .fetch_all(pg)
    .await
}

/// Since when work of these connections has waited longer than `after_secs`.
pub(super) async fn delayed_since(
    pg: &PgPool,
    ws: Uuid,
    provider: &str,
    after_secs: i64,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar!(
        r#"SELECT (extract(epoch FROM min(o.created_at)) * 1000)::bigint AS "since?"
           FROM workflow_outbox o
           WHERE o.workflow_id IN (SELECT 'sync/' || id FROM connections
                                   WHERE workspace_id = $1 AND provider = $3)
             AND o.created_at < now() - make_interval(secs => $2)"#,
        ws,
        after_secs as f64,
        provider
    )
    .fetch_one(pg)
    .await
}

/// How many connections a workspace has of each provider.
pub(crate) struct Count {
    pub provider: String,
    pub connections: i64,
    pub revoked: i64,
}

pub(crate) async fn counts(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Count>> {
    sqlx::query_as!(
        Count,
        r#"SELECT provider,
                  count(*) AS "connections!",
                  count(*) FILTER (WHERE revoked_at IS NOT NULL) AS "revoked!"
           FROM connections WHERE workspace_id = $1 GROUP BY provider"#,
        ws
    )
    .fetch_all(pg)
    .await
}

pub(super) async fn sweep_states(pg: &PgPool) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM connect_states WHERE expires_at < now()")
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) struct NewState<'a> {
    pub state_hash: Vec<u8>,
    pub workspace: Uuid,
    pub account: Uuid,
    pub minutes: i32,
    pub provider: &'a str,
    pub verifier: String,
}

pub(super) async fn keep_state(pg: &PgPool, s: NewState<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO connect_states (state_hash, workspace_id, account_id, provider, expires_at, verifier)
         VALUES ($1, $2, $3, $5, now() + make_interval(mins => $4), $6)",
        s.state_hash,
        s.workspace,
        s.account,
        s.minutes,
        s.provider,
        s.verifier
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// What a flow that came back was started with.
pub(super) struct Began {
    pub workspace_id: Uuid,
    pub verifier: Option<String>,
}

/// Take the state: it is found once.
pub(super) async fn claim_state(
    pg: &PgPool,
    state_hash: Vec<u8>,
    account: Uuid,
    provider: &str,
) -> sqlx::Result<Option<Began>> {
    sqlx::query_as!(
        Began,
        "DELETE FROM connect_states
         WHERE state_hash = $1 AND account_id = $2 AND provider = $3 AND expires_at > now()
         RETURNING workspace_id, verifier",
        state_hash,
        account,
        provider
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn slug(pg: &PgPool, ws: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT slug FROM workspaces_index WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(pg)
    .await
}

/// The external id of a connection of `provider` that is not `external_id`.
pub(super) async fn other_account(
    pg: &PgPool,
    ws: Uuid,
    provider: &str,
    external_id: &str,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT external_id FROM connections
             WHERE workspace_id = $1 AND provider = $2 AND external_id <> $3 LIMIT 1",
    )
    .bind(ws)
    .bind(provider)
    .bind(external_id)
    .fetch_optional(pg)
    .await
}

/// Delete the revoked connection of this account: its id, when there was one.
pub(super) async fn drop_revoked(
    tx: &mut PgConnection,
    provider: &str,
    external_id: &str,
    ws: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "DELETE FROM connections
             WHERE provider = $1 AND external_id = $2 AND workspace_id = $3
               AND revoked_at IS NOT NULL
             RETURNING id",
        provider,
        external_id,
        ws
    )
    .fetch_optional(&mut *tx)
    .await
}

/// Move the account's connection to the installation `external_id`.
pub(super) async fn move_installation(
    tx: &mut PgConnection,
    ws: Uuid,
    provider: &str,
    account: &str,
    external_id: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE connections SET external_id = $4
             WHERE id = (SELECT id FROM connections
                         WHERE workspace_id = $1 AND provider = $2 AND account = $3
                           AND external_id <> $4
                         ORDER BY revoked_at IS NULL DESC, created_at DESC LIMIT 1)
               AND NOT EXISTS (SELECT 1 FROM connections WHERE provider = $2 AND external_id = $4)",
        ws,
        provider,
        account,
        external_id
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub(super) struct NewConnection<'a> {
    pub workspace: Uuid,
    pub external_id: &'a str,
    pub account: &'a str,
    pub by: Uuid,
    pub provider: &'a str,
}

/// Keep or renew the connection: its id, or `None` when another workspace holds the account.
pub(super) async fn keep(
    tx: &mut PgConnection,
    c: NewConnection<'_>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, $6, $3, $4, $5)
         ON CONFLICT (provider, external_id) DO UPDATE
             SET account = $4, revoked_at = NULL, problem = NULL, created_by = $5
             WHERE connections.workspace_id = $2
         RETURNING id",
        Uuid::now_v7(),
        c.workspace,
        c.external_id,
        c.account,
        c.by,
        c.provider
    )
    .fetch_optional(&mut *tx)
    .await
}

pub(super) async fn exists(
    tx: &mut PgConnection,
    connection: Uuid,
    ws: Uuid,
    provider: &str,
) -> sqlx::Result<bool> {
    let found = sqlx::query_scalar!(
        "SELECT id FROM connections WHERE id = $1 AND workspace_id = $2 AND provider = $3",
        connection,
        ws,
        provider
    )
    .fetch_optional(&mut *tx)
    .await?;
    Ok(found.is_some())
}

pub(super) async fn external_id(
    pg: &PgPool,
    connection: Uuid,
    ws: Uuid,
    provider: &str,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT external_id FROM connections WHERE id = $1 AND workspace_id = $2 AND provider = $3",
        connection,
        ws,
        provider
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn delete(tx: &mut PgConnection, connection: Uuid) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM connections WHERE id = $1", connection)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

pub(super) struct Held {
    pub provider: String,
    pub external_id: String,
}

pub(super) async fn held(pg: &PgPool, connection: Uuid) -> sqlx::Result<Option<Held>> {
    sqlx::query_as!(
        Held,
        "SELECT provider, external_id FROM connections WHERE id = $1",
        connection
    )
    .fetch_optional(pg)
    .await
}
