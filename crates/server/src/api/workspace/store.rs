//! The queries behind who the caller is.
//!
//! Owns: the SQL of `workspace` (`accounts` and a member's workspaces, read only).
//! Not allowed: routes.
use sqlx::PgPool;
use uuid::Uuid;

pub(super) struct User {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) email: String,
}

pub(super) async fn user(pg: &PgPool, id: Uuid) -> sqlx::Result<User> {
    sqlx::query_as!(
        User,
        "SELECT id, name, email FROM accounts WHERE id = $1",
        id
    )
    .fetch_one(pg)
    .await
}

pub(super) struct Workspace {
    pub(super) id: Uuid,
    pub(super) slug: String,
    pub(super) name: String,
}

/// The workspaces of `account`, by name; only `lock` when given.
pub(super) async fn of_member(
    pg: &PgPool,
    account: Uuid,
    lock: Option<Uuid>,
) -> sqlx::Result<Vec<Workspace>> {
    sqlx::query_as!(
        Workspace,
        r#"SELECT w.workspace_id AS "id!", w.slug AS "slug!", w.name AS "name!"
           FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id
           WHERE m.account_id = $1 AND w.deleting_at IS NULL AND holds_role(w.workspace_id, $1) AND ($2::uuid IS NULL OR w.workspace_id = $2)
           ORDER BY w.name"#,
        account,
        lock
    )
    .fetch_all(pg)
    .await
}
