//! The query behind the consent screen.
//!
//! Owns: the SQL of `connected_apps` (a member's workspaces, read only). Not allowed: routes.
use super::ConsentWorkspace;
use sqlx::PgPool;
use uuid::Uuid;

/// The workspaces an app may be connected to by `account`; only `limit` when given.
pub(super) async fn workspaces(
    pg: &PgPool,
    account: Uuid,
    limit: Option<Uuid>,
) -> sqlx::Result<Vec<ConsentWorkspace>> {
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as("SELECT w.workspace_id, w.slug, w.name FROM workspaces_index w
         JOIN workspace_members m ON m.workspace_id = w.workspace_id
         WHERE m.account_id = $1 AND w.deleting_at IS NULL AND holds_role(w.workspace_id, $1) AND ($2::uuid IS NULL OR w.workspace_id = $2)
         ORDER BY w.name")
        .bind(account)
        .bind(limit)
        .fetch_all(pg)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, slug, name)| ConsentWorkspace { id, slug, name })
        .collect())
}
