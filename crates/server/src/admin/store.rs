//! The queries behind the settings lists of invitations and tokens.
//!
//! Owns: the SQL of `admin`. Not allowed: routes, permission checks or anything about a response.
use sqlx::PgPool;
use uuid::Uuid;

pub(super) struct Invitation {
    pub(super) id: Uuid,
    pub(super) email: String,
    pub(super) role: i16,
    pub(super) team_id: Option<Uuid>,
    pub(super) created_at: i64,
    pub(super) expires_at: i64,
    pub(super) invited_by: Option<String>,
}

/// The invitations of `ws` that can still be accepted, newest first.
pub(super) async fn open_invitations(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Invitation>> {
    sqlx::query_as!(
        Invitation,
        r#"SELECT i.id, i.email, i.role, i.team_id,
                  (extract(epoch FROM i.created_at) * 1000)::bigint AS "created_at!",
                  (extract(epoch FROM i.expires_at) * 1000)::bigint AS "expires_at!",
                  b.name AS "invited_by?"
           FROM invitations i LEFT JOIN accounts b ON b.id = i.invited_by
           WHERE i.workspace_id = $1 AND i.accepted_at IS NULL AND i.expires_at > now()
           ORDER BY i.created_at DESC, i.email"#,
        ws
    )
    .fetch_all(pg)
    .await
}

/// False when `ws` has no pending invitation of that id.
pub(super) async fn delete_invitation(pg: &PgPool, ws: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query!(
        "DELETE FROM invitations WHERE id = $1 AND workspace_id = $2 AND accepted_at IS NULL",
        id,
        ws
    )
    .execute(pg)
    .await?;
    Ok(r.rows_affected() > 0)
}

/// Give a pending invitation a new secret and 7 more days: false when there is none.
pub(super) async fn renew_invitation(
    pg: &PgPool,
    ws: Uuid,
    id: Uuid,
    hash: Vec<u8>,
) -> sqlx::Result<bool> {
    let r = sqlx::query!(
        "UPDATE invitations SET token_hash = $1, expires_at = now() + interval '7 days' WHERE id = $2 AND workspace_id = $3 AND accepted_at IS NULL",
        hash,
        id,
        ws
    )
    .execute(pg)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub(super) struct Token {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) scopes: String,
    pub(super) account_id: Uuid,
    pub(super) owner: String,
    pub(super) created_at: i64,
    pub(super) last_used_at: Option<i64>,
}

/// The live personal and agent tokens of `ws`: all of them for an admin, else `caller`'s own.
pub(super) async fn tokens(
    pg: &PgPool,
    ws: Uuid,
    admin: bool,
    caller: Uuid,
) -> sqlx::Result<Vec<Token>> {
    sqlx::query_as!(
        Token,
        r#"SELECT t.id, t.name, t.kind, t.scopes, t.account_id, o.name AS "owner!",
                  (extract(epoch FROM t.created_at) * 1000)::bigint AS "created_at!",
                  (extract(epoch FROM t.last_used_at) * 1000)::bigint AS "last_used_at?"
           FROM api_tokens t JOIN accounts o ON o.id = t.account_id
           WHERE t.workspace_id = $1 AND t.kind IN ('personal', 'agent')
             AND (t.expires_at IS NULL OR t.expires_at > now())
             AND ($2 OR (t.kind = 'personal' AND t.account_id = $3))
           ORDER BY t.created_at DESC, t.name"#,
        ws,
        admin,
        caller
    )
    .fetch_all(pg)
    .await
}

/// Delete a token the caller may revoke: false when there is none of that id for them.
pub(super) async fn delete_token(
    pg: &PgPool,
    ws: Uuid,
    id: Uuid,
    admin: bool,
    caller: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query!(
        "DELETE FROM api_tokens WHERE id = $1 AND workspace_id = $2 AND kind IN ('personal', 'agent') AND ($3 OR (kind = 'personal' AND account_id = $4))",
        id,
        ws,
        admin,
        caller
    )
    .execute(pg)
    .await?;
    Ok(r.rows_affected() > 0)
}
