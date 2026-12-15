//! Storage abstraction. `MemStore` (tests, simulation) and `PgStore` (production) implement it.
//!
//! The contract that makes sync correct: `StoreTx::lock` takes the per-workspace row lock
//! (`UPDATE workspace_sync_state ... RETURNING`) and holds it until commit, so commit order
//! equals sync_id order within a workspace.
use async_trait::async_trait;
use model::{ModelKind, Row};
use protocol::SyncAction;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("storage: {0}")]
    Other(String),
}
pub type StoreResult<T> = Result<T, StoreError>;

#[derive(Clone, Debug, PartialEq)]
pub struct StoredTx {
    pub ok: bool,
    pub sync_id: i64,
    pub error: Option<String>,
}

#[async_trait]
pub trait Store: Send + Sync + 'static {
    async fn begin(&self, ws: Uuid) -> StoreResult<Box<dyn StoreTx>>;
    async fn last_sync_id(&self, ws: Uuid) -> StoreResult<i64>;
    async fn min_retained(&self, ws: Uuid) -> StoreResult<i64>;
    /// Raw log range `(after, upto]` ordered by sync_id, unfiltered.
    async fn actions(
        &self,
        ws: Uuid,
        after: i64,
        upto: i64,
        limit: usize,
    ) -> StoreResult<Vec<SyncAction>>;
    /// Consistent snapshot of all rows in `groups` plus the sync_id it reflects.
    async fn snapshot(&self, ws: Uuid, groups: &[Uuid]) -> StoreResult<(i64, Vec<Row>)>;
    /// Rows whose `field` equals `value` (the BatchLoader path). Unfiltered; callers filter by group.
    async fn by_index(
        &self,
        ws: Uuid,
        model: ModelKind,
        field: &str,
        value: Uuid,
    ) -> StoreResult<Vec<Row>>;
    async fn get(&self, ws: Uuid, model: ModelKind, id: Uuid) -> StoreResult<Option<Row>>;
    /// Delete log entries with sync_id <= `upto` and raise `min_retained`.
    async fn compact(&self, ws: Uuid, upto: i64) -> StoreResult<u64>;
    async fn list_workspaces(&self) -> StoreResult<Vec<Uuid>>;
}

#[async_trait]
pub trait StoreTx: Send {
    /// Take the workspace write lock; returns the current last_sync_id.
    async fn lock(&mut self) -> StoreResult<i64>;
    /// Hint: look up the stored results of these transactions in one round trip so the
    /// following `tx_result` calls are free.
    async fn prefetch_tx_results(&mut self, _tx_ids: &[Uuid]) -> StoreResult<()> {
        Ok(())
    }
    /// Stored result for `tx_id`, including one recorded earlier in this same transaction.
    async fn tx_result(&mut self, tx_id: Uuid) -> StoreResult<Option<StoredTx>>;
    async fn get(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<Row>>;
    /// Fetch several rows in one round trip (missing ones are simply absent from the result).
    async fn get_many(&mut self, keys: &[(ModelKind, Uuid)]) -> StoreResult<Vec<Row>> {
        let mut out = Vec::with_capacity(keys.len());
        for (m, id) in keys {
            if let Some(r) = self.get(*m, *id).await? {
                out.push(r);
            }
        }
        Ok(out)
    }
    async fn put(&mut self, row: Row) -> StoreResult<()>;
    /// Who made a row whose model records no creator, when known. Server-only: never synced.
    async fn author(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<Uuid>>;
    /// Record who made a row. The first record stands, also after a delete and its undo.
    async fn set_author(&mut self, model: ModelKind, id: Uuid, user: Uuid) -> StoreResult<()>;
    /// The agents `user` added to this workspace.
    async fn agents_of(&mut self, _user: Uuid) -> StoreResult<Vec<Uuid>> {
        Ok(vec![])
    }
    async fn remove(&mut self, model: ModelKind, id: Uuid) -> StoreResult<()>;
    async fn find(&mut self, model: ModelKind, field: &str, value: Uuid) -> StoreResult<Vec<Row>>;
    /// Every live row of the workspace (maintenance only: `engine/repair.rs`).
    async fn all(&mut self) -> StoreResult<Vec<Row>>;
    /// Every live row of these kinds, for maintenance that needs no more than them.
    async fn of_kinds(&mut self, kinds: &[ModelKind]) -> StoreResult<Vec<Row>> {
        let mut rows = self.all().await?;
        rows.retain(|r| kinds.contains(&r.model));
        Ok(rows)
    }
    /// A deleted row kept aside for an undo (`engine/restore.rs`). Never part of `get`, `find`,
    /// snapshots or the log; `compact` drops old ones.
    async fn buried(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<Row>>;
    /// Keep (or replace) the buried copy of a row.
    async fn bury(&mut self, row: Row) -> StoreResult<()>;
    async fn unbury(&mut self, model: ModelKind, id: Uuid) -> StoreResult<()>;
    /// Monotonic per-key counter (issue numbers per team, cycle numbers).
    async fn next_number(&mut self, key: Uuid) -> StoreResult<i64>;
    /// Append log entries (already carrying consecutive sync_ids) and advance the counter.
    /// May be called several times per storage transaction; each call must continue from the
    /// last appended id.
    async fn append(&mut self, actions: Vec<SyncAction>) -> StoreResult<()>;
    /// Remember the outcome of `tx_id`. Not undone by `rollback_savepoint` (a rejection is
    /// recorded after rolling back), so call it outside the transaction's own savepoint.
    async fn record_tx(&mut self, tx_id: Uuid, r: StoredTx) -> StoreResult<()>;
    /// Open a (nestable) savepoint: group commit applies several client transactions in one
    /// storage transaction, one savepoint each, so a rejection undoes only its own writes.
    async fn savepoint(&mut self) -> StoreResult<()>;
    /// Undo everything since the innermost savepoint and close it. Writes made before the
    /// savepoint survive, as do all `record_tx` calls.
    async fn rollback_savepoint(&mut self) -> StoreResult<()>;
    /// Keep everything since the innermost savepoint and close it.
    async fn release_savepoint(&mut self) -> StoreResult<()>;
    async fn commit(self: Box<Self>) -> StoreResult<()>;
}
