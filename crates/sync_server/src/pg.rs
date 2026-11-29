//! PostgreSQL implementation of [`Store`]. One generic `entities` table plus `entity_refs`
//! (ADR 0006); the log is `sync_actions`. Every query is compile-time checked against the
//! migrated schema (`sqlx::query!`, ADR 0013; offline data in `.sqlx/`) and additionally covered
//! by `sqlx::test` integration tests.
use crate::store::*;
use async_trait::async_trait;
use model::*;
use protocol::{Action, SyncAction};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct PgStore {
    pub pool: PgPool,
}

impl From<sqlx::Error> for StoreError {
    fn from(e: sqlx::Error) -> Self {
        StoreError::Other(e.to_string())
    }
}

fn enc<T: serde::Serialize>(v: &T) -> StoreResult<Vec<u8>> {
    rmp_serde::to_vec_named(v).map_err(|e| StoreError::Other(format!("encode: {e}")))
}
fn dec<T: serde::de::DeserializeOwned>(b: &[u8]) -> StoreResult<T> {
    rmp_serde::from_slice(b).map_err(|e| StoreError::Other(format!("decode: {e}")))
}
fn action_code(a: Action) -> i16 {
    match a {
        Action::Insert => 0,
        Action::Update => 1,
        Action::Delete => 2,
        Action::Archive => 3,
        Action::Unarchive => 4,
        Action::Covering => 5,
    }
}
fn action_from(c: i16) -> Action {
    match c {
        0 => Action::Insert,
        1 => Action::Update,
        2 => Action::Delete,
        3 => Action::Archive,
        4 => Action::Unarchive,
        _ => Action::Covering,
    }
}
fn kind(name: &str) -> StoreResult<ModelKind> {
    ModelKind::from_name(name).ok_or_else(|| StoreError::Other(format!("unknown model {name}")))
}

impl PgStore {
    pub fn new(pool: PgPool) -> Self {
        PgStore { pool }
    }
    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!("../../migrations").run(&self.pool).await
    }
}

fn row_from(model: ModelKind, id: Uuid, fields: Vec<u8>, groups: Vec<Uuid>) -> StoreResult<Row> {
    Ok(Row {
        model,
        id,
        fields: dec(&fields)?,
        groups,
    })
}

#[async_trait]
impl Store for PgStore {
    async fn begin(&self, ws: Uuid) -> StoreResult<Box<dyn StoreTx>> {
        let tx = self.pool.begin().await?;
        Ok(Box::new(PgTx::new(tx, ws)))
    }

    async fn last_sync_id(&self, ws: Uuid) -> StoreResult<i64> {
        let r = sqlx::query_scalar!(
            "SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1",
            ws
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(r.unwrap_or(0))
    }

    async fn min_retained(&self, ws: Uuid) -> StoreResult<i64> {
        let r = sqlx::query_scalar!(
            "SELECT min_retained_sync_id FROM workspace_sync_state WHERE workspace_id = $1",
            ws
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(r.unwrap_or(0))
    }

    async fn actions(
        &self,
        ws: Uuid,
        after: i64,
        upto: i64,
        limit: usize,
    ) -> StoreResult<Vec<SyncAction>> {
        let rows = sqlx::query!(
            "SELECT sync_id, model, model_id, action, data, sync_groups, row_groups, tx_id, actor_id, created_at
             FROM sync_actions WHERE workspace_id = $1 AND sync_id > $2 AND sync_id <= $3 ORDER BY sync_id LIMIT $4",
            ws,
            after,
            upto,
            limit as i64
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|r| {
                Ok(SyncAction {
                    sync_id: r.sync_id,
                    model: kind(&r.model)?,
                    model_id: r.model_id,
                    action: action_from(r.action),
                    data: dec(&r.data)?,
                    groups: r.sync_groups,
                    row_groups: r.row_groups,
                    tx_id: r.tx_id,
                    actor_id: r.actor_id,
                    ts: r.created_at,
                })
            })
            .collect()
    }

    async fn snapshot(&self, ws: Uuid, groups: &[Uuid]) -> StoreResult<(i64, Vec<model::Row>)> {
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
            "SELECT model, id, fields, groups FROM entities WHERE workspace_id = $1 AND groups && $2",
            ws,
            groups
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

    async fn by_index(
        &self,
        ws: Uuid,
        model: ModelKind,
        field: &str,
        value: Uuid,
    ) -> StoreResult<Vec<model::Row>> {
        let rows = sqlx::query!(
            r#"SELECT e.id AS "id!", e.fields AS "fields!", e.groups AS "groups!" FROM entity_refs r
             JOIN entities e ON e.workspace_id = r.workspace_id AND e.model = r.model AND e.id = r.id
             WHERE r.workspace_id = $1 AND r.model = $2 AND r.field = $3 AND r.value = $4"#,
            ws,
            model.name(),
            field,
            value
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|r| row_from(model, r.id, r.fields, r.groups))
            .collect()
    }

    async fn get(&self, ws: Uuid, model: ModelKind, id: Uuid) -> StoreResult<Option<model::Row>> {
        let r = sqlx::query!(
            "SELECT fields, groups FROM entities WHERE workspace_id = $1 AND model = $2 AND id = $3",
            ws,
            model.name(),
            id
        )
        .fetch_optional(&self.pool)
        .await?;
        r.map(|r| row_from(model, id, r.fields, r.groups))
            .transpose()
    }

    async fn compact(&self, ws: Uuid, upto: i64) -> StoreResult<u64> {
        let mut tx = self.pool.begin().await?;
        // Take the workspace lock so min_retained and the log change atomically w.r.t. writers.
        sqlx::query!(
            "UPDATE workspace_sync_state SET min_retained_sync_id = GREATEST(min_retained_sync_id, $2) WHERE workspace_id = $1",
            ws,
            upto
        )
        .execute(&mut *tx)
        .await?;
        let n = sqlx::query!(
            "DELETE FROM sync_actions WHERE workspace_id = $1 AND sync_id <= $2",
            ws,
            upto
        )
        .execute(&mut *tx)
        .await?
        .rows_affected();
        sqlx::query!(
            "DELETE FROM applied_txs WHERE workspace_id = $1 AND sync_id <= $2 AND created_at < now() - interval '1 day'",
            ws,
            upto
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "DELETE FROM deleted_rows WHERE workspace_id = $1 AND deleted_at < now() - interval '30 days'",
            ws
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(n)
    }

    async fn list_workspaces(&self) -> StoreResult<Vec<Uuid>> {
        Ok(
            sqlx::query_scalar!("SELECT workspace_id FROM workspace_sync_state")
                .fetch_all(&self.pool)
                .await?,
        )
    }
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

/// A Postgres transaction. Beyond the SQL it is a write-through cache for the group-commit
/// hot path: the workspace lock excludes every other writer, so rows read once stay valid
/// until this transaction itself changes them, and the log/idempotency inserts are buffered
/// into one statement each at commit.
pub struct PgTx {
    tx: Transaction<'static, Postgres>,
    ws: Uuid,
    /// Counter value the next appended action must follow.
    appended_to: Option<i64>,
    /// Counter value `lock` returned.
    locked: Option<i64>,
    /// Open savepoints, innermost last (all named `sp`; SQL resolves to the innermost).
    savepoints: Vec<Savepoint>,
    /// The innermost savepoint was released but the RELEASE statement is not sent yet: it rides
    /// along with the next `SAVEPOINT` (one round trip instead of two per transaction).
    release_pending: bool,
    actions: Vec<SyncAction>,
    txs: Vec<(Uuid, StoredTx)>,
    known_txs: HashMap<Uuid, Option<StoredTx>>,
    rows: HashMap<(ModelKind, Uuid), Option<model::Row>>,
    finds: HashMap<(ModelKind, String, Uuid), Vec<model::Row>>,
}

struct Savepoint {
    appended_to: Option<i64>,
    actions: usize,
}

impl PgTx {
    fn new(tx: Transaction<'static, Postgres>, ws: Uuid) -> Self {
        PgTx {
            tx,
            ws,
            appended_to: None,
            locked: None,
            savepoints: vec![],
            release_pending: false,
            actions: vec![],
            txs: vec![],
            known_txs: HashMap::new(),
            rows: HashMap::new(),
            finds: HashMap::new(),
        }
    }
    fn invalidate(&mut self, model: ModelKind) {
        self.finds.retain(|k, _| k.0 != model);
    }
}

fn ref_pairs(row: &Row) -> Vec<(&'static str, Uuid)> {
    let mut out = vec![];
    for f in meta(row.model).fields.iter().filter(|f| f.indexed) {
        match row.fields.get(f.name) {
            Some(Value::Id(i)) => out.push((f.name, *i)),
            Some(Value::Ids(v)) => out.extend(v.iter().map(|i| (f.name, *i))),
            _ => {}
        }
    }
    out
}

#[async_trait]
impl StoreTx for PgTx {
    async fn lock(&mut self) -> StoreResult<i64> {
        // One statement: create-if-missing and take the row lock, held until commit
        // (commit order == sync_id order within a workspace).
        let last: i64 = sqlx::query_scalar!(
            "INSERT INTO workspace_sync_state (workspace_id) VALUES ($1) ON CONFLICT (workspace_id) DO UPDATE SET last_sync_id = workspace_sync_state.last_sync_id RETURNING last_sync_id",
            self.ws
        )
        .fetch_one(&mut *self.tx)
        .await?;
        self.locked = Some(last);
        self.appended_to = Some(last);
        Ok(last)
    }

    async fn prefetch_tx_results(&mut self, tx_ids: &[Uuid]) -> StoreResult<()> {
        let ids: Vec<Uuid> = tx_ids
            .iter()
            .copied()
            .filter(|i| !self.known_txs.contains_key(i))
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        let rows = sqlx::query!(
            "SELECT tx_id, ok, sync_id, error FROM applied_txs WHERE workspace_id = $1 AND tx_id = ANY($2)",
            self.ws,
            &ids
        )
        .fetch_all(&mut *self.tx)
        .await?;
        for i in &ids {
            self.known_txs.insert(*i, None);
        }
        for r in rows {
            self.known_txs.insert(
                r.tx_id,
                Some(StoredTx {
                    ok: r.ok,
                    sync_id: r.sync_id,
                    error: r.error,
                }),
            );
        }
        Ok(())
    }

    async fn tx_result(&mut self, tx_id: Uuid) -> StoreResult<Option<StoredTx>> {
        if let Some((_, r)) = self.txs.iter().find(|(i, _)| *i == tx_id) {
            return Ok(Some(r.clone()));
        }
        if let Some(r) = self.known_txs.get(&tx_id) {
            return Ok(r.clone());
        }
        let r = sqlx::query!(
            "SELECT ok, sync_id, error FROM applied_txs WHERE workspace_id = $1 AND tx_id = $2",
            self.ws,
            tx_id
        )
        .fetch_optional(&mut *self.tx)
        .await?;
        let r = r.map(|r| StoredTx {
            ok: r.ok,
            sync_id: r.sync_id,
            error: r.error,
        });
        self.known_txs.insert(tx_id, r.clone());
        Ok(r)
    }

    async fn get(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<model::Row>> {
        if let Some(r) = self.rows.get(&(model, id)) {
            return Ok(r.clone());
        }
        let r = sqlx::query!(
            "SELECT fields, groups FROM entities WHERE workspace_id = $1 AND model = $2 AND id = $3",
            self.ws,
            model.name(),
            id
        )
        .fetch_optional(&mut *self.tx)
        .await?;
        let r = r
            .map(|r| row_from(model, id, r.fields, r.groups))
            .transpose()?;
        self.rows.insert((model, id), r.clone());
        Ok(r)
    }

    async fn get_many(&mut self, keys: &[(ModelKind, Uuid)]) -> StoreResult<Vec<model::Row>> {
        let missing: Vec<(ModelKind, Uuid)> = keys
            .iter()
            .copied()
            .filter(|k| !self.rows.contains_key(k))
            .collect();
        if !missing.is_empty() {
            let models: Vec<&str> = missing.iter().map(|k| k.0.name()).collect();
            let ids: Vec<Uuid> = missing.iter().map(|k| k.1).collect();
            let rows = sqlx::query!(
                r#"SELECT e.model AS "model!", e.id AS "id!", e.fields AS "fields!", e.groups AS "groups!" FROM entities e JOIN UNNEST($2::text[], $3::uuid[]) AS k(model, id) ON e.workspace_id = $1 AND e.model = k.model AND e.id = k.id"#,
                self.ws,
                &models as &[&str],
                &ids
            )
            .fetch_all(&mut *self.tx)
            .await?;
            for k in &missing {
                self.rows.insert(*k, None);
            }
            for r in rows {
                let m = kind(&r.model)?;
                let id = r.id;
                let row = row_from(m, id, r.fields, r.groups)?;
                self.rows.insert((m, id), Some(row));
            }
        }
        let mut out = Vec::with_capacity(keys.len());
        let mut seen = std::collections::HashSet::new();
        for k in keys {
            if seen.insert(*k)
                && let Some(Some(r)) = self.rows.get(k)
            {
                out.push(r.clone());
            }
        }
        Ok(out)
    }

    async fn put(&mut self, row: model::Row) -> StoreResult<()> {
        // Entity upsert and secondary-index maintenance in a single round trip.
        // Invariant: only stale refs are deleted. Both parts see the same snapshot, so deleting
        // a ref the insert keeps would drop it (`ON CONFLICT` skips it, then it is removed).
        let bytes = enc(&row.fields)?;
        let pairs = ref_pairs(&row);
        let fields: Vec<&str> = pairs.iter().map(|p| p.0).collect();
        let values: Vec<Uuid> = pairs.iter().map(|p| p.1).collect();
        sqlx::query!(
            "WITH up AS (
                INSERT INTO entities (workspace_id, model, id, fields, groups) VALUES ($1,$2,$3,$4,$5)
                ON CONFLICT (workspace_id, model, id) DO UPDATE SET fields = EXCLUDED.fields, groups = EXCLUDED.groups
             ), del AS (
                DELETE FROM entity_refs r WHERE r.workspace_id = $1 AND r.model = $2 AND r.id = $3
                AND NOT EXISTS (SELECT 1 FROM UNNEST($6::text[], $7::uuid[]) AS k(f, v)
                    WHERE k.f = r.field AND k.v = r.value)
             )
             INSERT INTO entity_refs (workspace_id, model, field, value, id)
             SELECT $1, $2, f, v, $3 FROM UNNEST($6::text[], $7::uuid[]) AS t(f, v)
             ON CONFLICT DO NOTHING",
            self.ws,
            row.model.name(),
            row.id,
            bytes,
            &row.groups,
            &fields as &[&str],
            &values
        )
        .execute(&mut *self.tx)
        .await?;
        self.invalidate(row.model);
        self.rows.insert((row.model, row.id), Some(row));
        Ok(())
    }

    async fn remove(&mut self, model: ModelKind, id: Uuid) -> StoreResult<()> {
        sqlx::query!(
            "WITH d AS (DELETE FROM entities WHERE workspace_id = $1 AND model = $2 AND id = $3)
             DELETE FROM entity_refs WHERE workspace_id = $1 AND model = $2 AND id = $3",
            self.ws,
            model.name(),
            id
        )
        .execute(&mut *self.tx)
        .await?;
        self.invalidate(model);
        self.rows.insert((model, id), None);
        Ok(())
    }

    async fn find(
        &mut self,
        model: ModelKind,
        field: &str,
        value: Uuid,
    ) -> StoreResult<Vec<model::Row>> {
        let key = (model, field.to_string(), value);
        if let Some(r) = self.finds.get(&key) {
            return Ok(r.clone());
        }
        let rows = sqlx::query!(
            r#"SELECT e.id AS "id!", e.fields AS "fields!", e.groups AS "groups!" FROM entity_refs r
             JOIN entities e ON e.workspace_id = r.workspace_id AND e.model = r.model AND e.id = r.id
             WHERE r.workspace_id = $1 AND r.model = $2 AND r.field = $3 AND r.value = $4"#,
            self.ws,
            model.name(),
            field,
            value
        )
        .fetch_all(&mut *self.tx)
        .await?;
        let rows: Vec<model::Row> = rows
            .into_iter()
            .map(|r| row_from(model, r.id, r.fields, r.groups))
            .collect::<StoreResult<_>>()?;
        self.finds.insert(key, rows.clone());
        Ok(rows)
    }

    async fn all(&mut self) -> StoreResult<Vec<model::Row>> {
        let rows = sqlx::query!(
            "SELECT model, id, fields, groups FROM entities WHERE workspace_id = $1 ORDER BY model, id",
            self.ws
        )
        .fetch_all(&mut *self.tx)
        .await?;
        rows.into_iter()
            .map(|r| row_from(kind(&r.model)?, r.id, r.fields, r.groups))
            .collect()
    }

    async fn buried(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<model::Row>> {
        let r = sqlx::query!(
            "SELECT fields, groups FROM deleted_rows WHERE workspace_id = $1 AND model = $2 AND id = $3",
            self.ws,
            model.name(),
            id
        )
        .fetch_optional(&mut *self.tx)
        .await?;
        r.map(|r| row_from(model, id, r.fields, r.groups))
            .transpose()
    }

    async fn bury(&mut self, row: model::Row) -> StoreResult<()> {
        sqlx::query!(
            "INSERT INTO deleted_rows (workspace_id, model, id, fields, groups) VALUES ($1,$2,$3,$4,$5)
             ON CONFLICT (workspace_id, model, id) DO UPDATE SET fields = EXCLUDED.fields, groups = EXCLUDED.groups, deleted_at = now()",
            self.ws,
            row.model.name(),
            row.id,
            enc(&row.fields)?,
            &row.groups
        )
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    async fn unbury(&mut self, model: ModelKind, id: Uuid) -> StoreResult<()> {
        sqlx::query!(
            "DELETE FROM deleted_rows WHERE workspace_id = $1 AND model = $2 AND id = $3",
            self.ws,
            model.name(),
            id
        )
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    async fn next_number(&mut self, key: Uuid) -> StoreResult<i64> {
        Ok(sqlx::query_scalar!(
            "INSERT INTO counters (workspace_id, key, value) VALUES ($1, $2, 1) ON CONFLICT (workspace_id, key) DO UPDATE SET value = counters.value + 1 RETURNING value",
            self.ws,
            key
        )
        .fetch_one(&mut *self.tx)
        .await?)
    }

    async fn append(&mut self, actions: Vec<SyncAction>) -> StoreResult<()> {
        // Buffered; written (with the counter bump) in one statement at commit.
        let (Some(first), Some(last)) = (actions.first(), actions.last()) else {
            return Ok(());
        };
        let expected = self
            .appended_to
            .ok_or_else(|| StoreError::Other("append before lock".into()))?;
        if first.sync_id != expected + 1 {
            return Err(StoreError::Other(format!(
                "append out of order: expected {}, got {}",
                expected + 1,
                first.sync_id
            )));
        }
        self.appended_to = Some(last.sync_id);
        self.actions.extend(actions);
        Ok(())
    }

    async fn record_tx(&mut self, tx_id: Uuid, r: StoredTx) -> StoreResult<()> {
        // Buffered until commit; not undone by a savepoint rollback (record after it).
        self.known_txs.insert(tx_id, Some(r.clone()));
        self.txs.push((tx_id, r));
        Ok(())
    }

    async fn savepoint(&mut self) -> StoreResult<()> {
        if std::mem::take(&mut self.release_pending) {
            sqlx::raw_sql("RELEASE SAVEPOINT sp; SAVEPOINT sp")
                .execute(&mut *self.tx)
                .await?;
        } else {
            sqlx::query!("SAVEPOINT sp").execute(&mut *self.tx).await?;
        }
        self.savepoints.push(Savepoint {
            appended_to: self.appended_to,
            actions: self.actions.len(),
        });
        Ok(())
    }

    async fn rollback_savepoint(&mut self) -> StoreResult<()> {
        let sp = self
            .savepoints
            .pop()
            .ok_or_else(|| StoreError::Other("no savepoint".into()))?;
        if std::mem::take(&mut self.release_pending) {
            sqlx::raw_sql("RELEASE SAVEPOINT sp; ROLLBACK TO SAVEPOINT sp; RELEASE SAVEPOINT sp")
                .execute(&mut *self.tx)
                .await?;
        } else {
            sqlx::raw_sql("ROLLBACK TO SAVEPOINT sp; RELEASE SAVEPOINT sp")
                .execute(&mut *self.tx)
                .await?;
        }
        self.appended_to = sp.appended_to;
        self.actions.truncate(sp.actions);
        // Reads inside the savepoint may describe rows that no longer exist.
        self.rows.clear();
        self.finds.clear();
        Ok(())
    }

    async fn release_savepoint(&mut self) -> StoreResult<()> {
        self.savepoints
            .pop()
            .ok_or_else(|| StoreError::Other("no savepoint".into()))?;
        if self.release_pending {
            sqlx::query!("RELEASE SAVEPOINT sp")
                .execute(&mut *self.tx)
                .await?;
        }
        self.release_pending = true;
        Ok(())
    }

    async fn commit(mut self: Box<Self>) -> StoreResult<()> {
        if let (Some(last), Some(expected)) = (self.actions.last().map(|a| a.sync_id), self.locked)
        {
            let a = &self.actions;
            let list = |f: fn(&SyncAction) -> String| -> Vec<String> { a.iter().map(f).collect() };
            let join = |v: &[Uuid]| {
                v.iter()
                    .map(|u| u.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let datas = a
                .iter()
                .map(|x| enc(&x.data))
                .collect::<StoreResult<Vec<_>>>()?;
            let n = sqlx::query!(
                "WITH ins AS (
                    INSERT INTO sync_actions (workspace_id, sync_id, model, model_id, action, data, sync_groups, row_groups, tx_id, actor_id, created_at)
                    SELECT $1, t.sync_id, t.model, t.model_id, t.action, t.data,
                           string_to_array(t.sg, ',')::uuid[], string_to_array(t.rg, ',')::uuid[],
                           t.tx_id, t.actor_id, t.ts
                    FROM UNNEST($2::bigint[], $3::text[], $4::uuid[], $5::smallint[], $6::bytea[], $7::text[], $8::text[], $9::uuid[], $10::uuid[], $11::bigint[])
                         AS t(sync_id, model, model_id, action, data, sg, rg, tx_id, actor_id, ts)
                 )
                 UPDATE workspace_sync_state SET last_sync_id = $12 WHERE workspace_id = $1 AND last_sync_id = $13",
                self.ws,
                &a.iter().map(|x| x.sync_id).collect::<Vec<_>>(),
                &list(|x| x.model.name().to_string()),
                &a.iter().map(|x| x.model_id).collect::<Vec<_>>(),
                &a.iter().map(|x| action_code(x.action)).collect::<Vec<_>>(),
                &datas,
                &a.iter().map(|x| join(&x.groups)).collect::<Vec<_>>(),
                &a.iter().map(|x| join(&x.row_groups)).collect::<Vec<_>>(),
                &a.iter().map(|x| x.tx_id).collect::<Vec<_>>(),
                &a.iter().map(|x| x.actor_id).collect::<Vec<_>>(),
                &a.iter().map(|x| x.ts).collect::<Vec<_>>(),
                last,
                expected
            )
            .execute(&mut *self.tx)
            .await?
            .rows_affected();
            if n != 1 {
                return Err(StoreError::Other(
                    "sync counter moved under the lock".into(),
                ));
            }
        }
        if !self.txs.is_empty() {
            let txs = &self.txs;
            sqlx::query!(
                "INSERT INTO applied_txs (workspace_id, tx_id, ok, sync_id, error) SELECT $1, t.tx_id, t.ok, t.sync_id, t.error FROM UNNEST($2::uuid[], $3::bool[], $4::bigint[], $5::text[]) AS t(tx_id, ok, sync_id, error) ON CONFLICT DO NOTHING",
                self.ws,
                &txs.iter().map(|t| t.0).collect::<Vec<_>>(),
                &txs.iter().map(|t| t.1.ok).collect::<Vec<_>>(),
                &txs.iter().map(|t| t.1.sync_id).collect::<Vec<_>>(),
                &txs.iter().map(|t| t.1.error.clone()).collect::<Vec<_>>() as &[Option<String>]
            )
            .execute(&mut *self.tx)
            .await?;
        }
        self.tx.commit().await?;
        Ok(())
    }
}
