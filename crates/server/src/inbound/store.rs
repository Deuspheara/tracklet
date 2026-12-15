//! The queries behind issues from email.
//!
//! Owns: the SQL of `inbound` (`inbound_addresses`, `inbound_reply_tokens`, `inbound_mails`; the
//! sender's account, read only). Not allowed: routes, or deciding what a mail may do.
use sqlx::PgPool;
use uuid::Uuid;

/// The workspace and team of an address's local part.
pub(super) async fn team_of(pg: &PgPool, local: &str) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let found = sqlx::query!(
        "SELECT workspace_id, team_id FROM inbound_addresses WHERE local_part = $1",
        local
    )
    .fetch_optional(pg)
    .await?;
    Ok(found.map(|r| (r.workspace_id, r.team_id)))
}

/// Who and what a reply token answers: workspace, issue, user.
pub(super) async fn reply_of(
    pg: &PgPool,
    hash: Vec<u8>,
) -> sqlx::Result<Option<(Uuid, Uuid, Uuid)>> {
    let found = sqlx::query!(
        "SELECT workspace_id, issue_id, user_id FROM inbound_reply_tokens
             WHERE token_hash = $1 AND expires_at > now()",
        hash
    )
    .fetch_optional(pg)
    .await?;
    Ok(found.map(|r| (r.workspace_id, r.issue_id, r.user_id)))
}

/// False when this mail was received before. One still only "received" after five minutes was
/// cut off (a restart, a dropped request) before it made anything: the retry takes it over.
pub(super) async fn receive_once(
    pg: &PgPool,
    key: &[u8],
    ws: Uuid,
    team: Option<Uuid>,
) -> sqlx::Result<bool> {
    let made = sqlx::query!(
        "INSERT INTO inbound_mails (message_hash, workspace_id, team_id, outcome)
         VALUES ($1, $2, $3, 'received')
         ON CONFLICT (message_hash) DO UPDATE SET received_at = now()
         WHERE inbound_mails.outcome = 'received'
           AND inbound_mails.received_at < now() - interval '5 minutes'",
        key,
        ws,
        team
    )
    .execute(pg)
    .await?;
    Ok(made.rows_affected() == 1)
}

pub(super) async fn forget(pg: &PgPool, key: &[u8]) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM inbound_mails WHERE message_hash = $1", key)
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) async fn record(pg: &PgPool, key: &[u8], outcome: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE inbound_mails SET outcome = $2 WHERE message_hash = $1",
        key,
        outcome
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// The person, not an agent, of `ws` with this verified address.
pub(super) async fn member_by_email(
    pg: &PgPool,
    ws: Uuid,
    email: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT a.id FROM accounts a JOIN workspace_members m ON m.account_id = a.id
         WHERE m.workspace_id = $1 AND lower(a.email) = $2 AND a.kind = 0
           AND holds_role($1, a.id)",
        ws,
        email
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn add_reply_token(
    pg: &PgPool,
    hash: Vec<u8>,
    (ws, issue, user): (Uuid, Uuid, Uuid),
    days: i32,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO inbound_reply_tokens (token_hash, workspace_id, issue_id, user_id, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5))",
        hash,
        ws,
        issue,
        user,
        days
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Forget outcomes older than `keep_days`, and reply tokens past their time.
pub(super) async fn prune(pg: &PgPool, keep_days: i32) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM inbound_mails WHERE received_at < now() - make_interval(days => $1)",
        keep_days
    )
    .execute(pg)
    .await?;
    sqlx::query!("DELETE FROM inbound_reply_tokens WHERE expires_at < now()")
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) async fn address(pg: &PgPool, ws: Uuid, team: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT local_part FROM inbound_addresses WHERE workspace_id = $1 AND team_id = $2",
        ws,
        team
    )
    .fetch_optional(pg)
    .await
}

/// Mails to the team that made nothing.
pub(super) async fn refused(pg: &PgPool, ws: Uuid, team: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM inbound_mails
           WHERE workspace_id = $1 AND team_id = $2 AND outcome NOT IN ('created', 'duplicate')"#,
        ws,
        team
    )
    .fetch_one(pg)
    .await
}

pub(super) async fn set_address(
    pg: &PgPool,
    ws: Uuid,
    team: Uuid,
    local: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO inbound_addresses (team_id, workspace_id, local_part) VALUES ($1, $2, $3)
         ON CONFLICT (team_id) DO UPDATE SET local_part = EXCLUDED.local_part, created_at = now()",
        team,
        ws,
        local
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) async fn remove_address(pg: &PgPool, ws: Uuid, team: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM inbound_addresses WHERE workspace_id = $1 AND team_id = $2",
        ws,
        team
    )
    .execute(pg)
    .await?;
    Ok(())
}
