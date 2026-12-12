//! The queries behind who is signed in.
//!
//! Owns: the SQL of `session` (`accounts` and a member's workspaces, read only).
//! Not allowed: routes, or starting a session (`auth`).
use super::{Account, WorkspaceRef};
use sqlx::PgPool;
use uuid::Uuid;

pub(super) async fn account(pg: &PgPool, id: Uuid) -> sqlx::Result<Account> {
    sqlx::query_as!(
        Account,
        "SELECT id, email, name FROM accounts WHERE id = $1",
        id
    )
    .fetch_one(pg)
    .await
}

/// The workspaces open to `account`, by name; only `limit` when given.
pub(super) async fn workspaces(
    pg: &PgPool,
    account: Uuid,
    limit: Option<Uuid>,
) -> sqlx::Result<Vec<WorkspaceRef>> {
    let found = sqlx::query!(
        r#"SELECT w.workspace_id AS "workspace_id!", w.slug AS "slug!", w.name AS "name!" FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id WHERE m.account_id = $1 AND w.deleting_at IS NULL AND holds_role(w.workspace_id, $1) AND ($2::uuid IS NULL OR w.workspace_id = $2) ORDER BY w.name"#,
        account,
        limit
    )
    .fetch_all(pg)
    .await?;
    Ok(found
        .into_iter()
        .map(|w| WorkspaceRef {
            id: w.workspace_id,
            slug: w.slug,
            name: w.name,
        })
        .collect())
}
