//! The queries behind accounts, sessions, workspaces, invitations and tokens.
//!
//! Owns: the SQL of `auth`. Not allowed: routes, permission checks or anything about a response.
use super::Proof;
use sqlx::PgPool;
use uuid::Uuid;

/// The id and name of the account with this address.
pub(super) async fn account_by_email(
    pg: &PgPool,
    email: &str,
) -> sqlx::Result<Option<(Uuid, String)>> {
    let r = sqlx::query!("SELECT id, name FROM accounts WHERE email = $1", email)
        .fetch_optional(pg)
        .await?;
    Ok(r.map(|r| (r.id, r.name)))
}

/// Add an account for `email`; nothing when the address already has one.
pub(super) async fn insert_account(
    pg: &PgPool,
    id: Uuid,
    email: &str,
    name: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO accounts (id, email, name) VALUES ($1,$2,$3) ON CONFLICT (email) DO NOTHING",
        id,
        email,
        name
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// A 90 day session, limited to `workspace` when one is given, opened now by `proof`.
pub(super) async fn insert_session(
    pg: &PgPool,
    hash: Vec<u8>,
    account: Uuid,
    name: &str,
    workspace: Option<Uuid>,
    proof: Proof,
) -> sqlx::Result<()> {
    let (method, passkey, restore) = match proof {
        Proof::Mail => ("mail", None, None),
        Proof::Passkey(key) => ("passkey", Some(key), None),
        Proof::Restore { key, passkey } => ("restore", passkey, Some(key)),
        Proof::Password => ("password", None, None),
    };
    sqlx::query(
        "INSERT INTO api_tokens (token_hash, account_id, kind, scopes, name, expires_at, workspace_id, auth_method, authed_at, credential_id, restore_key_id)
         VALUES ($1,$2,'session','read write comment',$3, now() + interval '90 days', $4, $5, now(), $6, $7)",
    )
    .bind(hash)
    .bind(account)
    .bind(name)
    .bind(workspace)
    .bind(method)
    .bind(passkey)
    .bind(restore)
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) struct Account {
    pub(super) id: Uuid,
    pub(super) email: String,
    pub(super) name: String,
    pub(super) kind: i16,
}

pub(super) async fn account(pg: &PgPool, id: Uuid) -> sqlx::Result<Account> {
    sqlx::query_as!(
        Account,
        "SELECT id, email, name, kind FROM accounts WHERE id = $1",
        id
    )
    .fetch_one(pg)
    .await
}

pub(super) struct WorkspaceRow {
    pub(super) workspace_id: Uuid,
    pub(super) slug: String,
    pub(super) name: String,
}

/// The workspaces of `account` by name, only `lock` when the caller is limited to one.
pub(super) async fn workspaces_of(
    pg: &PgPool,
    account: Uuid,
    lock: Option<Uuid>,
) -> sqlx::Result<Vec<WorkspaceRow>> {
    sqlx::query_as!(
        WorkspaceRow,
        r#"SELECT w.workspace_id AS "workspace_id!", w.slug AS "slug!", w.name AS "name!" FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id WHERE m.account_id = $1 AND w.deleting_at IS NULL AND holds_role(w.workspace_id, $1) AND ($2::uuid IS NULL OR w.workspace_id = $2) ORDER BY w.name"#,
        account,
        lock
    )
    .fetch_all(pg)
    .await
}

/// The email, name and kind of an account.
pub(super) async fn profile(pg: &PgPool, account: Uuid) -> sqlx::Result<(String, String, i16)> {
    let acc = sqlx::query!(
        "SELECT email, name, kind FROM accounts WHERE id = $1",
        account
    )
    .fetch_one(pg)
    .await?;
    Ok((acc.email, acc.name, acc.kind))
}

/// List a new workspace: false when the slug is taken.
pub(super) async fn index_workspace(
    pg: &PgPool,
    ws: Uuid,
    slug: &str,
    name: &str,
) -> sqlx::Result<bool> {
    let r = sqlx::query!(
        "INSERT INTO workspaces_index (workspace_id, slug, name) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        ws,
        slug,
        name
    )
    .execute(pg)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub(super) async fn add_member(pg: &PgPool, ws: Uuid, account: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2)",
        ws,
        account
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Like `add_member`, for someone who may be one already.
pub(super) async fn keep_member(pg: &PgPool, ws: Uuid, account: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        ws,
        account
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) struct NewInvitation<'a> {
    pub(super) hash: Vec<u8>,
    pub(super) workspace: Uuid,
    pub(super) email: &'a str,
    pub(super) role: i16,
    pub(super) team: Option<Uuid>,
    pub(super) by: Uuid,
}

/// One pending invitation per address: a new one replaces the old, so revoking it revokes all.
pub(super) async fn replace_invitation(pg: &PgPool, new: NewInvitation<'_>) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    sqlx::query!(
        "DELETE FROM invitations WHERE workspace_id = $1 AND email = $2 AND accepted_at IS NULL",
        new.workspace,
        new.email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO invitations (token_hash, workspace_id, email, role, team_id, invited_by, expires_at) VALUES ($1,$2,$3,$4,$5,$6, now() + interval '7 days')",
        new.hash,
        new.workspace,
        new.email,
        new.role,
        new.team,
        new.by
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// The inviter's name and the workspace's, as an invitation mail shows them.
pub(super) async fn invitation_names(
    pg: &PgPool,
    inviter: Uuid,
    ws: Uuid,
) -> sqlx::Result<(String, String)> {
    sqlx::query_as(
        "SELECT a.name, w.name FROM accounts a, workspaces_index w
         WHERE a.id = $1 AND w.workspace_id = $2",
    )
    .bind(inviter)
    .bind(ws)
    .fetch_one(pg)
    .await
}

pub(super) struct Invited {
    pub(super) email: String,
    pub(super) workspace_id: Uuid,
    pub(super) invited_by: Option<Uuid>,
}

/// The address a still open invitation was sent to, and who sent it.
pub(super) async fn invited(pg: &PgPool, hash: &[u8]) -> sqlx::Result<Option<Invited>> {
    sqlx::query_as!(
        Invited,
        "SELECT email, workspace_id, invited_by FROM invitations WHERE token_hash = $1 AND accepted_at IS NULL AND expires_at > now()",
        hash
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn account_email(pg: &PgPool, account: Uuid) -> sqlx::Result<String> {
    let r = sqlx::query!("SELECT email FROM accounts WHERE id = $1", account)
        .fetch_one(pg)
        .await?;
    Ok(r.email)
}

pub(super) struct Claimed {
    pub(super) workspace_id: Uuid,
    pub(super) role: i16,
    pub(super) team_id: Option<Uuid>,
}

/// Spend a still open invitation: it loses cleanly against a concurrent revoke or second accept.
pub(super) async fn claim_invitation(pg: &PgPool, hash: &[u8]) -> sqlx::Result<Option<Claimed>> {
    sqlx::query_as!(
        Claimed,
        "UPDATE invitations i SET accepted_at = now() WHERE token_hash = $1 AND accepted_at IS NULL AND expires_at > now() AND NOT EXISTS (SELECT 1 FROM workspaces_index w WHERE w.workspace_id = i.workspace_id AND w.deleting_at IS NOT NULL) RETURNING workspace_id, role, team_id",
        hash
    )
    .fetch_optional(pg)
    .await
}

/// Rename an agent that is a member of `ws`: false when it has none of that id.
pub(super) async fn rename_agent(
    pg: &PgPool,
    ws: Uuid,
    agent: Uuid,
    name: &str,
) -> sqlx::Result<bool> {
    let renamed = sqlx::query_scalar!(
        "UPDATE accounts SET name = $3 WHERE id = $2 AND kind = 1
           AND EXISTS (SELECT 1 FROM workspace_members m WHERE m.workspace_id = $1 AND m.account_id = $2)
         RETURNING id",
        ws,
        agent,
        name
    )
    .fetch_optional(pg)
    .await?;
    Ok(renamed.is_some())
}

pub(super) async fn insert_agent_account(
    pg: &PgPool,
    id: Uuid,
    email: String,
    name: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO accounts (id, email, name, kind) VALUES ($1,$2,$3,1)",
        id,
        email,
        name
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// What is stored of a new agent or personal token.
pub(super) struct NewToken<'a> {
    pub(super) hash: Vec<u8>,
    pub(super) account: Uuid,
    pub(super) workspace: Uuid,
    pub(super) scopes: &'a str,
    pub(super) name: &'a str,
}

/// Who added an agent: it loses what they lose.
pub(super) async fn record_agent_creator(
    pg: &PgPool,
    ws: Uuid,
    agent: Uuid,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO agent_creators (workspace_id, agent_id, created_by) VALUES ($1,$2,$3)
         ON CONFLICT DO NOTHING",
        ws,
        agent,
        by
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) async fn insert_agent_token(pg: &PgPool, t: NewToken<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO api_tokens (token_hash, account_id, workspace_id, kind, scopes, name) VALUES ($1,$2,$3,'agent',$4,$5)",
        t.hash,
        t.account,
        t.workspace,
        t.scopes,
        t.name
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) async fn insert_personal_token(pg: &PgPool, t: NewToken<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO api_tokens (token_hash, account_id, workspace_id, kind, scopes, name) VALUES ($1,$2,$3,'personal',$4,$5)",
        t.hash,
        t.account,
        t.workspace,
        t.scopes,
        t.name
    )
    .execute(pg)
    .await?;
    Ok(())
}
