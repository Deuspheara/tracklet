use super::Key;
use model::*;
use protocol::Transaction;
use std::collections::BTreeMap;
use uuid::Uuid;

/// What must be written to the local database (one SQLite transaction per batch).
#[derive(Default, Debug, Clone)]
pub struct PersistBatch {
    pub replace_all: bool,
    pub cursor: Option<i64>,
    pub groups: Option<Vec<Uuid>>,
    pub rows: BTreeMap<Key, Option<Row>>,
    pub outbox_put: Vec<Transaction>,
    pub outbox_del: Vec<Uuid>,
}
impl PersistBatch {
    /// Fold a later batch into this one (the persistence thread writes merged batches).
    pub fn merge(&mut self, later: PersistBatch) {
        // A replacement supersedes the synced data, never what is owed to the outbox.
        if later.replace_all {
            self.replace_all = true;
            self.cursor = None;
            self.groups = None;
            self.rows.clear();
        }
        self.cursor = later.cursor.or(self.cursor);
        self.groups = later.groups.or(self.groups.take());
        self.rows.extend(later.rows);
        for tx in later.outbox_put {
            self.outbox_del.retain(|d| *d != tx.tx_id);
            self.outbox_put.retain(|t| t.tx_id != tx.tx_id);
            self.outbox_put.push(tx);
        }
        for id in later.outbox_del {
            self.outbox_put.retain(|t| t.tx_id != id);
            self.outbox_del.push(id);
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.replace_all
            && self.cursor.is_none()
            && self.groups.is_none()
            && self.rows.is_empty()
            && self.outbox_put.is_empty()
            && self.outbox_del.is_empty()
    }
}
