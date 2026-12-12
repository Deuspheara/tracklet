//! The queries of linking a person to Slack.
//!
//! Owns: reading and writing links and the one-time values that make them. Tables:
//! `chat_identities`, `connect_states` (kind `slack_identity`).
//! Not allowed: deciding who may link.
use crate::state::*;
use connectors::slack::identity::Person;
use sqlx::PgPool;
use uuid::Uuid;

/// The kind of connect value that links a person.
const KIND: &str = "slack_identity";
const STATE_MINUTES: i32 = 10;

/// Whether `account` is (still) a member of `ws`.
pub(crate) async fn member(st: &AppState, ws: Uuid, account: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM workspace_members WHERE workspace_id = $1 AND account_id = $2)
                AND holds_role($1, $2)",
    )
    .bind(ws)
    .bind(account)
    .fetch_one(&st.pg)
    .await
}

/// The Tracklet account Slack user `user` of `connection` linked.
pub(super) async fn account_of(pg: &PgPool, connection: Uuid, user: &str) -> Option<Uuid> {
    sqlx::query_scalar(
        "SELECT account_id FROM chat_identities WHERE connection_id = $1 AND external_user = $2",
    )
    .bind(connection)
    .bind(user)
    .fetch_optional(pg)
    .await
    .ok()
    .flatten()
}

/// Forget `account`'s link through `connection`, as well as that can be done.
pub(super) async fn forget(pg: &PgPool, connection: Uuid, account: Uuid) {
    let _ = sqlx::query("DELETE FROM chat_identities WHERE connection_id = $1 AND account_id = $2")
        .bind(connection)
        .bind(account)
        .execute(pg)
        .await;
}

/// The Slack account `account` linked in `ws`, by name, when there is one.
pub(crate) async fn linked(st: &AppState, ws: Uuid, account: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT i.name FROM chat_identities i
         JOIN connections c ON c.id = i.connection_id AND c.revoked_at IS NULL
         WHERE i.workspace_id = $1 AND i.account_id = $2
         ORDER BY i.created_at DESC LIMIT 1",
    )
    .bind(ws)
    .bind(account)
    .fetch_optional(&st.pg)
    .await
}

/// The live Slack connection of `ws` people link to (the first made).
pub(crate) async fn connection_of(st: &AppState, ws: Uuid) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "SELECT id, external_id FROM connections
         WHERE workspace_id = $1 AND provider = 'slack' AND revoked_at IS NULL
         ORDER BY created_at LIMIT 1",
    )
    .bind(ws)
    .fetch_optional(&st.pg)
    .await
}

/// Keep the one-time value `state` for `account` to link with `connection`.
pub(super) async fn begin(
    pg: &PgPool,
    state: &str,
    ws: Uuid,
    account: Uuid,
    nonce: &str,
    connection: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM connect_states WHERE expires_at < now()")
        .execute(pg)
        .await?;
    sqlx::query(
        "INSERT INTO connect_states
             (state_hash, workspace_id, account_id, provider, expires_at, verifier, connection_id)
         VALUES ($1, $2, $3, $4, now() + make_interval(mins => $5), $6, $7)",
    )
    .bind(hash_token(state))
    .bind(ws)
    .bind(account)
    .bind(KIND)
    .bind(STATE_MINUTES)
    .bind(nonce)
    .bind(connection)
    .execute(pg)
    .await?;
    Ok(())
}

/// Workspace, nonce and connection of a value taken back.
pub(super) type Began = (Uuid, Option<String>, Option<Uuid>);

/// Take `state` back: once, by the account it was made for, before it expires.
pub(super) async fn claim(pg: &PgPool, state: &str, account: Uuid) -> sqlx::Result<Option<Began>> {
    sqlx::query_as(
        "DELETE FROM connect_states
         WHERE state_hash = $1 AND account_id = $2 AND provider = $3 AND expires_at > now()
         RETURNING workspace_id, verifier, connection_id",
    )
    .bind(hash_token(state))
    .bind(account)
    .bind(KIND)
    .fetch_optional(pg)
    .await
}

pub(super) async fn slug_of(pg: &PgPool, ws: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
        .bind(ws)
        .fetch_optional(pg)
        .await
}

/// The Slack workspace of `connection`, while it is a live one of `ws`.
pub(super) async fn team_of(
    pg: &PgPool,
    connection: Uuid,
    ws: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT external_id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'slack' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(pg)
    .await
}

/// Forget `account`'s Slack link in `ws`.
pub(crate) async fn unlink(st: &AppState, ws: Uuid, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM chat_identities WHERE workspace_id = $1 AND account_id = $2")
        .bind(ws)
        .bind(account)
        .execute(&st.pg)
        .await?;
    Ok(())
}

/// Link `who` to `account`: one Slack user per account, one account per Slack user, so linking
/// again replaces.
pub(super) async fn relink(
    pg: &PgPool,
    connection: Uuid,
    ws: Uuid,
    account: Uuid,
    who: &Person,
    now: i64,
) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    sqlx::query(
        "DELETE FROM chat_identities
         WHERE connection_id = $1 AND (account_id = $2 OR external_user = $3)",
    )
    .bind(connection)
    .bind(account)
    .bind(&who.user)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO chat_identities
             (connection_id, external_user, account_id, workspace_id, name, upto)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(connection)
    .bind(&who.user)
    .bind(account)
    .bind(ws)
    .bind(&who.name)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}
