//! Every query of the OAuth routes and of what they do.
//!
//! Owns: the rows of `oauth_requests`, `oauth_codes`, `oauth_grants`, `oauth_refresh` and the
//! access tokens of `api_tokens`, `revoke_grant`, `prune`. `clients` queries `oauth_clients`
//! for itself.
//! Not allowed: deciding who gets what, or answering HTTP.
use crate::state::{AppState, OAUTH_TOKEN};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// End grant `id` of `account`: its families, access tokens, gate run tokens and webhook
/// subscriptions, in one transaction. Whether there was one.
pub async fn revoke_grant(st: &AppState, account: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let mut tx = st.pg.begin().await?;
    // Calls still waiting for a person cannot act without the grant: close them.
    sqlx::query(
        "UPDATE ai_approvals SET status = 'void'
         WHERE status = 'pending'
           AND call_id IN (SELECT id FROM ai_tool_calls WHERE grant_id = $1)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE ai_tool_calls SET status = 'expired', finished_at = now()
         WHERE grant_id = $1 AND status IN ('proposed', 'waiting')",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // Tokens, codes, refresh tokens and subscriptions go with the grant (foreign keys).
    let gone = sqlx::query("DELETE FROM oauth_grants WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(gone.rows_affected() > 0)
}

/// Forget what has expired: requests, codes, refresh tokens, and clients that registered
/// themselves or were read from their document and never got a grant within a day.
pub async fn prune(pg: &PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM oauth_requests WHERE expires_at < now() - interval '1 hour'")
        .execute(pg)
        .await?;
    sqlx::query("DELETE FROM oauth_codes WHERE expires_at < now() - interval '1 day'")
        .execute(pg)
        .await?;
    sqlx::query("DELETE FROM oauth_refresh WHERE expires_at < now()")
        .execute(pg)
        .await?;
    sqlx::query(
        "DELETE FROM oauth_clients c WHERE c.registration = 'dynamic'
           AND c.created_at < now() - interval '1 day'
           AND NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = c.client_id)",
    )
    .execute(pg)
    .await?;
    // A document read again is fresh again, and a request still open keeps its client.
    sqlx::query(
        "DELETE FROM oauth_clients c WHERE c.registration = 'metadata'
           AND c.fetched_at < now() - interval '1 day'
           AND NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = c.client_id)
           AND NOT EXISTS (SELECT 1 FROM oauth_requests r
                           WHERE r.client_id = c.client_id AND r.expires_at > now())",
    )
    .execute(pg)
    .await?;
    // A grant nobody used for 90 days ends.
    sqlx::query(
        "DELETE FROM oauth_grants
         WHERE coalesce(last_used_at, created_at) < now() - interval '90 days'",
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// A request to keep until the person answers it.
pub(super) struct NewRequest<'a> {
    pub id_hash: Vec<u8>,
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub code_challenge: &'a str,
    pub scopes: String,
    pub state: Option<&'a str>,
    pub resource: Option<&'a str>,
    pub minutes: i32,
}

pub(super) async fn keep_request(pg: &PgPool, r: NewRequest<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO oauth_requests
             (id, client_id, redirect_uri, code_challenge, scopes, state, resource, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, now() + make_interval(mins => $8))",
    )
    .bind(r.id_hash)
    .bind(r.client_id)
    .bind(r.redirect_uri)
    .bind(r.code_challenge)
    .bind(r.scopes)
    .bind(r.state)
    .bind(r.resource)
    .bind(r.minutes)
    .execute(pg)
    .await?;
    Ok(())
}

/// Client, redirect address, code challenge, scopes and state.
pub(super) type RequestRow = (String, String, String, String, Option<String>);

pub(super) async fn open_request(pg: &PgPool, id_hash: &[u8]) -> sqlx::Result<Option<RequestRow>> {
    sqlx::query_as(
        "SELECT client_id, redirect_uri, code_challenge, scopes, state FROM oauth_requests
         WHERE id = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(id_hash)
    .fetch_optional(pg)
    .await
}

/// Mark the request answered; whether it was still open.
pub(super) async fn claim_request(tx: &mut PgConnection, id_hash: &[u8]) -> sqlx::Result<bool> {
    let claimed = sqlx::query(
        "UPDATE oauth_requests SET used_at = now()
         WHERE id = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(id_hash)
    .execute(&mut *tx)
    .await?;
    Ok(claimed.rows_affected() > 0)
}

/// The grant of this app for this person in this workspace, made or updated.
pub(super) async fn grant(
    tx: &mut PgConnection,
    client_id: &str,
    account: Uuid,
    workspace: Uuid,
    kind: &str,
    scopes: &str,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO oauth_grants (id, client_id, account_id, workspace_id, kind, scopes)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (client_id, account_id, workspace_id)
         DO UPDATE SET scopes = $6, kind = $5
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(client_id)
    .bind(account)
    .bind(workspace)
    .bind(kind)
    .bind(scopes)
    .fetch_one(&mut *tx)
    .await
}

/// The token families a grant has given.
pub(super) async fn families(tx: &mut PgConnection, grant: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT DISTINCT family_id FROM oauth_refresh WHERE grant_id = $1
         UNION SELECT family_id FROM api_tokens WHERE grant_id = $1 AND family_id IS NOT NULL",
    )
    .bind(grant)
    .fetch_all(&mut *tx)
    .await
}

pub(super) struct NewCode<'a> {
    pub code_hash: Vec<u8>,
    pub grant: Uuid,
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub code_challenge: &'a str,
    pub family: Uuid,
    pub seconds: i32,
}

pub(super) async fn keep_code(tx: &mut PgConnection, c: NewCode<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO oauth_codes
             (code_hash, grant_id, client_id, redirect_uri, code_challenge, family_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(secs => $7))",
    )
    .bind(c.code_hash)
    .bind(c.grant)
    .bind(c.client_id)
    .bind(c.redirect_uri)
    .bind(c.code_challenge)
    .bind(c.family)
    .bind(f64::from(c.seconds))
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Grant, client, redirect address, code challenge, family, and whether it was still alive.
pub(super) type CodeRow = (Uuid, String, String, String, Uuid, bool);

/// Mark an unused code used and answer what it stands for.
pub(super) async fn claim_code(
    tx: &mut PgConnection,
    code_hash: &[u8],
) -> sqlx::Result<Option<CodeRow>> {
    sqlx::query_as(
        "UPDATE oauth_codes SET used_at = now()
         WHERE code_hash = $1 AND used_at IS NULL
         RETURNING grant_id, client_id, redirect_uri, code_challenge, family_id,
                   expires_at > now()",
    )
    .bind(code_hash)
    .fetch_optional(&mut *tx)
    .await
}

pub(super) async fn code_family(
    tx: &mut PgConnection,
    code_hash: &[u8],
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT family_id FROM oauth_codes WHERE code_hash = $1")
        .bind(code_hash)
        .fetch_optional(&mut *tx)
        .await
}

/// Grant, family, owning client, used, used within the grace, still alive.
pub(super) type RefreshRow = (Uuid, Uuid, String, bool, bool, bool);

/// The refresh token, its row locked until the transaction ends.
pub(super) async fn lock_refresh(
    tx: &mut PgConnection,
    token_hash: &[u8],
    grace_seconds: i32,
) -> sqlx::Result<Option<RefreshRow>> {
    sqlx::query_as(
        "SELECT r.grant_id, r.family_id, g.client_id, r.used_at IS NOT NULL,
                coalesce(r.used_at > now() - make_interval(secs => $2), false),
                r.expires_at > now()
         FROM oauth_refresh r JOIN oauth_grants g ON g.id = r.grant_id
         WHERE r.token_hash = $1 FOR UPDATE OF r",
    )
    .bind(token_hash)
    .bind(f64::from(grace_seconds))
    .fetch_optional(&mut *tx)
    .await
}

pub(super) async fn use_refresh(tx: &mut PgConnection, token_hash: &[u8]) -> sqlx::Result<()> {
    sqlx::query("UPDATE oauth_refresh SET used_at = now() WHERE token_hash = $1")
        .bind(token_hash)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Account, workspace, scopes and kind of a grant.
pub(super) type GrantRow = (Uuid, Uuid, String, String);

pub(super) async fn grant_of(tx: &mut PgConnection, grant: Uuid) -> sqlx::Result<Option<GrantRow>> {
    sqlx::query_as("SELECT account_id, workspace_id, scopes, kind FROM oauth_grants WHERE id = $1")
        .bind(grant)
        .fetch_optional(&mut *tx)
        .await
}

/// End the access tokens of a family.
pub(super) async fn delete_access(tx: &mut PgConnection, family: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM api_tokens WHERE family_id = $1 AND kind = $2")
        .bind(family)
        .bind(OAUTH_TOKEN)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

pub(super) struct NewAccess<'a> {
    pub token_hash: Vec<u8>,
    pub account: Uuid,
    pub workspace: Uuid,
    pub scopes: &'a str,
    pub seconds: i64,
    pub grant: Uuid,
    pub family: Uuid,
}

pub(super) async fn keep_access(tx: &mut PgConnection, t: NewAccess<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO api_tokens
             (token_hash, account_id, workspace_id, kind, scopes, name, expires_at, grant_id,
              family_id)
         VALUES ($1, $2, $3, $4, $5, 'connected app', now() + make_interval(secs => $6), $7, $8)",
    )
    .bind(t.token_hash)
    .bind(t.account)
    .bind(t.workspace)
    .bind(OAUTH_TOKEN)
    .bind(t.scopes)
    .bind(t.seconds as f64)
    .bind(t.grant)
    .bind(t.family)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub(super) async fn keep_refresh(
    tx: &mut PgConnection,
    token_hash: &[u8],
    grant: Uuid,
    family: Uuid,
    parent: Option<&[u8]>,
    days: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO oauth_refresh (token_hash, grant_id, family_id, parent_hash, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5))",
    )
    .bind(token_hash)
    .bind(grant)
    .bind(family)
    .bind(parent)
    .bind(days)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// End the pair issued from refresh token `parent` (its refresh token and the family's access
/// token, which is the newest).
pub(super) async fn end_children(tx: &mut PgConnection, parent: &[u8]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM oauth_refresh WHERE parent_hash = $1")
        .bind(parent)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// End every refresh and access token of `family`.
pub(super) async fn end_family(tx: &mut PgConnection, family: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM oauth_refresh WHERE family_id = $1")
        .bind(family)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM api_tokens WHERE family_id = $1")
        .bind(family)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// The family of `client`'s refresh token.
pub(super) async fn refresh_family(
    tx: &mut PgConnection,
    token_hash: &[u8],
    client_id: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT r.family_id FROM oauth_refresh r JOIN oauth_grants g ON g.id = r.grant_id
         WHERE r.token_hash = $1 AND g.client_id = $2",
    )
    .bind(token_hash)
    .bind(client_id)
    .fetch_optional(&mut *tx)
    .await
}

/// End `client`'s access token.
pub(super) async fn delete_access_token(
    tx: &mut PgConnection,
    token_hash: &[u8],
    client_id: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM api_tokens t USING oauth_grants g
         WHERE t.token_hash = $1 AND t.kind = $2 AND g.id = t.grant_id
           AND g.client_id = $3",
    )
    .bind(token_hash)
    .bind(OAUTH_TOKEN)
    .bind(client_id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Id, name, redirect addresses, registration, kind, workspace, scopes, created, last used,
/// changes in 30 days, webhooks.
pub(super) type ConnectedRow = (
    Uuid,
    String,
    Vec<String>,
    String,
    String,
    Uuid,
    String,
    i64,
    Option<i64>,
    i64,
    i64,
);

pub(super) async fn connected(
    pg: &PgPool,
    account: Uuid,
    workspace: Option<Uuid>,
) -> sqlx::Result<Vec<ConnectedRow>> {
    sqlx::query_as(
        "SELECT g.id, c.name, c.redirect_uris, c.registration, g.kind, g.workspace_id, g.scopes,
                (extract(epoch FROM g.created_at) * 1000)::bigint,
                (extract(epoch FROM g.last_used_at) * 1000)::bigint,
                (SELECT count(*) FROM change_origins o
                 WHERE o.grant_id = g.id AND o.at > now() - interval '30 days'),
                (SELECT count(*) FROM webhooks w WHERE w.grant_id = g.id)
         FROM oauth_grants g JOIN oauth_clients c ON c.client_id = g.client_id
         WHERE g.account_id = $1 AND ($2::uuid IS NULL OR g.workspace_id = $2)
         ORDER BY g.created_at DESC",
    )
    .bind(account)
    .bind(workspace)
    .fetch_all(pg)
    .await
}

/// The workspace of `account`'s grant; `None` when it is not theirs.
pub(super) async fn grant_workspace(
    pg: &PgPool,
    grant: Uuid,
    account: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT workspace_id FROM oauth_grants WHERE id = $1 AND account_id = $2")
        .bind(grant)
        .bind(account)
        .fetch_optional(pg)
        .await
}

/// Model, row, action and time (ms) of the latest changes a grant made.
pub(super) async fn grant_changes(
    pg: &PgPool,
    workspace: Uuid,
    grant: Uuid,
) -> sqlx::Result<Vec<(String, Uuid, i16, i64)>> {
    sqlx::query_as(
        "SELECT s.model, s.model_id, s.action, s.created_at
         FROM (SELECT tx_id, sync_id FROM change_origins
               WHERE workspace_id = $1 AND grant_id = $2 AND sync_id IS NOT NULL
               ORDER BY at DESC LIMIT 20) o
         JOIN sync_actions s ON s.workspace_id = $1 AND s.tx_id = o.tx_id
              AND s.sync_id BETWEEN o.sync_id - 500 AND o.sync_id
         WHERE s.action <> 5
         ORDER BY s.sync_id DESC LIMIT 50",
    )
    .bind(workspace)
    .bind(grant)
    .fetch_all(pg)
    .await
}
