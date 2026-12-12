//! In-memory store: deterministic, used by the simulation and unit tests.
use crate::store::*;
use async_trait::async_trait;
use futures::lock::{Mutex, OwnedMutexGuard};
use model::{ModelKind, Row};
use parking_lot::Mutex as PlMutex;
use protocol::SyncAction;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Default)]
pub struct WsState {
    rows: HashMap<ModelKind, BTreeMap<Uuid, Row>>,
    log: Vec<SyncAction>,
    last: i64,
    min_retained: i64,
    txs: HashMap<Uuid, StoredTx>,
    counters: HashMap<Uuid, i64>,
    /// Deleted rows kept for an undo; never pruned here (tests and simulation are short).
    buried: HashMap<(ModelKind, Uuid), Row>,
    authors: HashMap<(ModelKind, Uuid), Uuid>,
}

#[derive(Clone, Default)]
pub struct MemStore {
    spaces: Arc<PlMutex<BTreeMap<Uuid, Arc<Mutex<WsState>>>>>,
}

impl MemStore {
    pub fn new() -> Self {
        Self::default()
    }
    fn space(&self, ws: Uuid) -> Arc<Mutex<WsState>> {
        self.spaces.lock().entry(ws).or_default().clone()
    }
    /// Test helper: whole-state dump of live rows.
    pub async fn dump(&self, ws: Uuid) -> Vec<Row> {
        let s = self.space(ws);
        let g = s.lock().await;
        g.rows.values().flat_map(|m| m.values().cloned()).collect()
    }
}

pub struct MemTx {
    guard: OwnedMutexGuard<WsState>,
    writes: HashMap<(ModelKind, Uuid), Option<Row>>,
    appended: Vec<SyncAction>,
    counters: HashMap<Uuid, i64>,
    txs: Vec<(Uuid, StoredTx)>,
    buried: HashMap<(ModelKind, Uuid), Option<Row>>,
    authors: HashMap<(ModelKind, Uuid), Uuid>,
    savepoints: Vec<Snapshot>,
}

/// State captured by `savepoint`: the overlay is small (one batch), so cloning is fine.
struct Snapshot {
    writes: HashMap<(ModelKind, Uuid), Option<Row>>,
    appended: usize,
    counters: HashMap<Uuid, i64>,
    txs: usize,
    buried: HashMap<(ModelKind, Uuid), Option<Row>>,
    authors: HashMap<(ModelKind, Uuid), Uuid>,
}

#[async_trait]
impl Store for MemStore {
    async fn begin(&self, ws: Uuid) -> StoreResult<Box<dyn StoreTx>> {
        let guard = self.space(ws).lock_owned().await;
        Ok(Box::new(MemTx {
            guard,
            writes: HashMap::new(),
            appended: vec![],
            counters: HashMap::new(),
            txs: vec![],
            buried: HashMap::new(),
            authors: HashMap::new(),
            savepoints: vec![],
        }))
    }
    async fn last_sync_id(&self, ws: Uuid) -> StoreResult<i64> {
        Ok(self.space(ws).lock().await.last)
    }
    async fn min_retained(&self, ws: Uuid) -> StoreResult<i64> {
        Ok(self.space(ws).lock().await.min_retained)
    }
    async fn actions(
        &self,
        ws: Uuid,
        after: i64,
        upto: i64,
        limit: usize,
    ) -> StoreResult<Vec<SyncAction>> {
        let s = self.space(ws);
        let g = s.lock().await;
        Ok(g.log
            .iter()
            .filter(|a| a.sync_id > after && a.sync_id <= upto)
            .take(limit)
            .cloned()
            .collect())
    }
    async fn snapshot(&self, ws: Uuid, groups: &[Uuid]) -> StoreResult<(i64, Vec<Row>)> {
        let s = self.space(ws);
        let g = s.lock().await;
        let rows = g
            .rows
            .values()
            .flat_map(|m| m.values())
            .filter(|r| r.groups.iter().any(|x| groups.contains(x)))
            .cloned()
            .collect();
        Ok((g.last, rows))
    }
    async fn by_index(
        &self,
        ws: Uuid,
        model: ModelKind,
        field: &str,
        value: Uuid,
    ) -> StoreResult<Vec<Row>> {
        let s = self.space(ws);
        let g = s.lock().await;
        Ok(g.rows
            .get(&model)
            .map(|m| {
                m.values()
                    .filter(|r| matches_field(r, field, value))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default())
    }
    async fn get(&self, ws: Uuid, model: ModelKind, id: Uuid) -> StoreResult<Option<Row>> {
        let s = self.space(ws);
        let g = s.lock().await;
        Ok(g.rows.get(&model).and_then(|m| m.get(&id)).cloned())
    }
    async fn compact(&self, ws: Uuid, upto: i64) -> StoreResult<u64> {
        let s = self.space(ws);
        let mut g = s.lock().await;
        let before = g.log.len();
        g.log.retain(|a| a.sync_id > upto);
        g.min_retained = g.min_retained.max(upto);
        Ok((before - g.log.len()) as u64)
    }
    async fn list_workspaces(&self) -> StoreResult<Vec<Uuid>> {
        Ok(self.spaces.lock().keys().copied().collect())
    }
}

fn matches_field(r: &Row, field: &str, value: Uuid) -> bool {
    match r.fields.get(field) {
        Some(model::Value::Id(i)) => *i == value,
        Some(model::Value::Ids(v)) => v.contains(&value),
        _ => false,
    }
}

#[async_trait]
impl StoreTx for MemTx {
    async fn lock(&mut self) -> StoreResult<i64> {
        Ok(self.guard.last)
    }
    async fn tx_result(&mut self, tx_id: Uuid) -> StoreResult<Option<StoredTx>> {
        // Results recorded earlier in this same transaction count (duplicate tx in a batch).
        if let Some((_, r)) = self.txs.iter().find(|(id, _)| *id == tx_id) {
            return Ok(Some(r.clone()));
        }
        Ok(self.guard.txs.get(&tx_id).cloned())
    }
    async fn get(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<Row>> {
        if let Some(w) = self.writes.get(&(model, id)) {
            return Ok(w.clone());
        }
        Ok(self
            .guard
            .rows
            .get(&model)
            .and_then(|m| m.get(&id))
            .cloned())
    }
    async fn put(&mut self, row: Row) -> StoreResult<()> {
        self.writes.insert((row.model, row.id), Some(row));
        Ok(())
    }
    async fn remove(&mut self, model: ModelKind, id: Uuid) -> StoreResult<()> {
        self.writes.insert((model, id), None);
        Ok(())
    }
    async fn find(&mut self, model: ModelKind, field: &str, value: Uuid) -> StoreResult<Vec<Row>> {
        let mut out: BTreeMap<Uuid, Row> = self
            .guard
            .rows
            .get(&model)
            .map(|m| {
                m.iter()
                    .filter(|(_, r)| matches_field(r, field, value))
                    .map(|(k, r)| (*k, r.clone()))
                    .collect()
            })
            .unwrap_or_default();
        for ((m, id), w) in &self.writes {
            if *m != model {
                continue;
            }
            match w {
                Some(r) if matches_field(r, field, value) => {
                    out.insert(*id, r.clone());
                }
                _ => {
                    out.remove(id);
                }
            }
        }
        Ok(out.into_values().collect())
    }
    async fn buried(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<Row>> {
        Ok(match self.buried.get(&(model, id)) {
            Some(w) => w.clone(),
            None => self.guard.buried.get(&(model, id)).cloned(),
        })
    }
    async fn bury(&mut self, row: Row) -> StoreResult<()> {
        self.buried.insert((row.model, row.id), Some(row));
        Ok(())
    }
    async fn unbury(&mut self, model: ModelKind, id: Uuid) -> StoreResult<()> {
        self.buried.insert((model, id), None);
        Ok(())
    }
    async fn author(&mut self, model: ModelKind, id: Uuid) -> StoreResult<Option<Uuid>> {
        let key = (model, id);
        let kept = self.guard.authors.get(&key);
        Ok(kept.or_else(|| self.authors.get(&key)).copied())
    }
    async fn set_author(&mut self, model: ModelKind, id: Uuid, user: Uuid) -> StoreResult<()> {
        self.authors.entry((model, id)).or_insert(user);
        Ok(())
    }
    async fn all(&mut self) -> StoreResult<Vec<Row>> {
        let mut out: BTreeMap<(ModelKind, Uuid), Row> = self
            .guard
            .rows
            .values()
            .flat_map(|m| m.values())
            .map(|r| ((r.model, r.id), r.clone()))
            .collect();
        for (key, w) in &self.writes {
            match w {
                Some(r) => out.insert(*key, r.clone()),
                None => out.remove(key),
            };
        }
        Ok(out.into_values().collect())
    }
    async fn next_number(&mut self, key: Uuid) -> StoreResult<i64> {
        let cur = self
            .counters
            .get(&key)
            .copied()
            .or_else(|| self.guard.counters.get(&key).copied())
            .unwrap_or(0)
            + 1;
        self.counters.insert(key, cur);
        Ok(cur)
    }
    async fn append(&mut self, actions: Vec<SyncAction>) -> StoreResult<()> {
        self.appended.extend(actions);
        Ok(())
    }
    async fn record_tx(&mut self, tx_id: Uuid, r: StoredTx) -> StoreResult<()> {
        self.txs.push((tx_id, r));
        Ok(())
    }
    async fn savepoint(&mut self) -> StoreResult<()> {
        self.savepoints.push(Snapshot {
            writes: self.writes.clone(),
            appended: self.appended.len(),
            counters: self.counters.clone(),
            txs: self.txs.len(),
            buried: self.buried.clone(),
            authors: self.authors.clone(),
        });
        Ok(())
    }
    async fn rollback_savepoint(&mut self) -> StoreResult<()> {
        let s = self
            .savepoints
            .pop()
            .ok_or_else(|| StoreError::Other("no savepoint".into()))?;
        self.writes = s.writes;
        self.appended.truncate(s.appended);
        self.counters = s.counters;
        self.txs.truncate(s.txs);
        self.buried = s.buried;
        self.authors = s.authors;
        Ok(())
    }
    async fn release_savepoint(&mut self) -> StoreResult<()> {
        self.savepoints
            .pop()
            .map(|_| ())
            .ok_or_else(|| StoreError::Other("no savepoint".into()))
    }
    async fn commit(mut self: Box<Self>) -> StoreResult<()> {
        let g = &mut *self.guard;
        for ((m, id), w) in self.writes.drain() {
            match w {
                Some(r) => {
                    g.rows.entry(m).or_default().insert(id, r);
                }
                None => {
                    if let Some(map) = g.rows.get_mut(&m) {
                        map.remove(&id);
                    }
                }
            }
        }
        for a in self.appended.drain(..) {
            g.last = g.last.max(a.sync_id);
            g.log.push(a);
        }
        for (key, w) in self.buried.drain() {
            match w {
                Some(r) => g.buried.insert(key, r),
                None => g.buried.remove(&key),
            };
        }
        g.counters.extend(self.counters.drain());
        for (key, user) in self.authors.drain() {
            g.authors.entry(key).or_insert(user);
        }
        for (id, r) in self.txs.drain(..) {
            g.txs.insert(id, r);
        }
        Ok(())
    }
}
