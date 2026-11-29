//! In-memory object pool with secondary indexes and change events.
use model::*;
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Updated,
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub model: ModelKind,
    pub id: Uuid,
    pub kind: ChangeKind,
}

type IndexKey = (ModelKind, &'static str);

#[derive(Default)]
pub struct Pool {
    rows: HashMap<ModelKind, HashMap<Uuid, Row>>,
    indexes: HashMap<IndexKey, HashMap<Uuid, BTreeSet<Uuid>>>,
    changes: Vec<Change>,
}

impl Pool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, model: ModelKind, id: Uuid) -> Option<&Row> {
        self.rows.get(&model)?.get(&id)
    }
    pub fn len(&self, model: ModelKind) -> usize {
        self.rows.get(&model).map_or(0, HashMap::len)
    }
    pub fn is_empty(&self) -> bool {
        self.rows.values().all(HashMap::is_empty)
    }
    pub fn all(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        self.rows.get(&model).into_iter().flat_map(HashMap::values)
    }
    /// Ids of rows whose indexed `field` references `value`.
    pub fn by_index(
        &self,
        model: ModelKind,
        field: &str,
        value: Uuid,
    ) -> impl Iterator<Item = &Row> + '_ {
        let field = meta(model).field(field).map(|f| f.name);
        let ids = field
            .and_then(|f| self.indexes.get(&(model, f)))
            .and_then(|m| m.get(&value));
        ids.into_iter()
            .flatten()
            .filter_map(move |id| self.get(model, *id))
    }
    pub fn index_count(&self, model: ModelKind, field: &str, value: Uuid) -> usize {
        let field = meta(model).field(field).map(|f| f.name);
        field
            .and_then(|f| self.indexes.get(&(model, f)))
            .and_then(|m| m.get(&value))
            .map_or(0, BTreeSet::len)
    }

    fn index_keys(row: &Row) -> Vec<(&'static str, Uuid)> {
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

    fn unindex(&mut self, row: &Row) {
        for (f, v) in Self::index_keys(row) {
            if let Some(m) = self.indexes.get_mut(&(row.model, f))
                && let Some(s) = m.get_mut(&v)
            {
                s.remove(&row.id);
                if s.is_empty() {
                    m.remove(&v);
                }
            }
        }
    }

    /// Insert or replace a row, maintaining indexes. Returns the previous row.
    pub fn set(&mut self, row: Row) -> Option<Row> {
        let (model, id) = (row.model, row.id);
        let old = self.rows.entry(model).or_default().remove(&id);
        if let Some(o) = &old {
            if o == &row {
                self.rows.entry(model).or_default().insert(id, row);
                return old;
            }
            self.unindex(o);
        }
        for (f, v) in Self::index_keys(&row) {
            self.indexes
                .entry((model, f))
                .or_default()
                .entry(v)
                .or_default()
                .insert(id);
        }
        self.rows.entry(model).or_default().insert(id, row);
        self.changes.push(Change {
            model,
            id,
            kind: if old.is_some() {
                ChangeKind::Updated
            } else {
                ChangeKind::Added
            },
        });
        old
    }

    pub fn remove(&mut self, model: ModelKind, id: Uuid) -> Option<Row> {
        let old = self.rows.get_mut(&model)?.remove(&id)?;
        self.unindex(&old);
        self.changes.push(Change {
            model,
            id,
            kind: ChangeKind::Removed,
        });
        Some(old)
    }

    pub fn clear(&mut self) {
        let keys: Vec<(ModelKind, Uuid)> = self
            .rows
            .iter()
            .flat_map(|(m, r)| r.keys().map(|i| (*m, *i)))
            .collect();
        for (m, i) in keys {
            self.remove(m, i);
        }
        self.indexes.clear();
    }

    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// Deterministic dump for comparison in tests and the simulation.
    pub fn dump(&self) -> Vec<Row> {
        let mut v: Vec<Row> = self
            .rows
            .values()
            .flat_map(|m| m.values().cloned())
            .collect();
        v.sort_by_key(|r| (r.model, r.id));
        v
    }
}
