//! Reads of many rows: the server's own read models, and the loads of maintenance passes.
//!
//! Owns: `PgStore::{everything, recently_changed, log_position, rows}`, `all`, `of_kinds`.
//! Must not: write, or filter by who may read: callers do that.
use super::*;
use sqlx::PgConnection;

/// Every live row of the workspace, within the caller's transaction.
pub(super) async fn all(tx: &mut PgConnection, ws: Uuid) -> StoreResult<Vec<model::Row>> {
    let rows = sqlx::query!(
        "SELECT model, id, fields, groups FROM entities WHERE workspace_id = $1 ORDER BY model, id",
        ws
    )
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|r| row_from(kind(&r.model)?, r.id, r.fields, r.groups))
        .collect()
}

/// As `all`, of these kinds only.
pub(super) async fn of_kinds(
    tx: &mut PgConnection,
    ws: Uuid,
    kinds: &[ModelKind],
) -> StoreResult<Vec<model::Row>> {
    let models: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
    let rows = sqlx::query!(
        "SELECT model, id, fields, groups FROM entities WHERE workspace_id = $1 AND model = ANY($2) ORDER BY model, id",
        ws,
        &models as &[&str]
    )
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|r| row_from(kind(&r.model)?, r.id, r.fields, r.groups))
        .collect()
}

impl PgStore {
    /// Every row of a workspace with the sync_id they reflect, whoever may read them. For the
    /// server's own read models, which filter per caller afterwards.
    pub async fn everything(&self, ws: Uuid) -> StoreResult<(i64, Vec<model::Row>)> {
        let mut tx = self.pool.begin().await?;
        sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
        let last: i64 = sqlx::query_scalar!(
            "SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1",
            ws
        )
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(0);
        let rows = sqlx::query!(
            "SELECT model, id, fields, groups FROM entities WHERE workspace_id = $1",
            ws
        )
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let rows = rows
            .into_iter()
            .map(|r| row_from(kind(&r.model)?, r.id, r.fields, r.groups))
            .collect::<StoreResult<Vec<_>>>()?;
        Ok((last, rows))
    }

    /// Up to `limit` workspaces, the one changed last first.
    pub async fn recently_changed(&self, limit: i64) -> StoreResult<Vec<Uuid>> {
        Ok(sqlx::query_scalar!(
            "SELECT s.workspace_id FROM workspace_sync_state s
             JOIN sync_actions a
               ON a.workspace_id = s.workspace_id AND a.sync_id = s.last_sync_id
             ORDER BY a.created_at DESC LIMIT $1",
            limit
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Where the workspace's log stands, in one statement: its last sync id and the point up to
    /// which entries have been compacted away.
    pub async fn log_position(&self, ws: Uuid) -> StoreResult<(i64, i64)> {
        let r = sqlx::query!(
            "SELECT last_sync_id, min_retained_sync_id FROM workspace_sync_state WHERE workspace_id = $1",
            ws
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(r.map_or((0, 0), |r| (r.last_sync_id, r.min_retained_sync_id)))
    }

    /// The rows named by `keys`, in one statement; one that is gone is absent from the answer.
    pub async fn rows(&self, ws: Uuid, keys: &[(ModelKind, Uuid)]) -> StoreResult<Vec<model::Row>> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let models: Vec<&str> = keys.iter().map(|k| k.0.name()).collect();
        let ids: Vec<Uuid> = keys.iter().map(|k| k.1).collect();
        let rows = sqlx::query!(
            r#"SELECT e.model AS "model!", e.id AS "id!", e.fields AS "fields!", e.groups AS "groups!" FROM entities e JOIN UNNEST($2::text[], $3::uuid[]) AS k(model, id) ON e.workspace_id = $1 AND e.model = k.model AND e.id = k.id"#,
            ws,
            &models as &[&str],
            &ids
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|r| row_from(kind(&r.model)?, r.id, r.fields, r.groups))
            .collect()
    }
}
