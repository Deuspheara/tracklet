use crate::PersistBatch;
use model::Row;
use protocol::Transaction;
use uuid::Uuid;

/// Everything restored from the local database at start.
#[derive(Default)]
pub struct LoadedState {
    pub rows: Vec<Row>,
    pub cursor: i64,
    pub groups: Vec<Uuid>,
    pub outbox: Vec<Transaction>,
    pub loaded_keys: Vec<(model::ModelKind, String, Uuid)>,
    pub workspace_id: Option<Uuid>,
}

#[derive(Debug, thiserror::Error)]
#[error("local store: {0}")]
pub struct LocalStoreError(pub String);

/// A comment whose text matches a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentHit {
    pub issue: Uuid,
    pub comment: Uuid,
    /// The words around the match, on one line.
    pub snippet: String,
}

/// Persistence behind the client core. Implemented by `store_sqlite`; the in-memory
/// implementation below backs tests. Writes are batched by the caller, one transaction each.
pub trait LocalStore: Send {
    /// Rows and metadata, or `None` for an empty database or a schema_hash mismatch (wiped).
    fn load(&mut self) -> Result<Option<LoadedState>, LocalStoreError>;
    fn apply(&mut self, batch: PersistBatch) -> Result<(), LocalStoreError>;
    fn mark_loaded(
        &mut self,
        keys: Vec<(model::ModelKind, String, Uuid)>,
    ) -> Result<(), LocalStoreError>;
    fn save_ui_snapshot(&mut self, bytes: Vec<u8>) -> Result<(), LocalStoreError>;
    fn load_ui_snapshot(&mut self) -> Result<Option<Vec<u8>>, LocalStoreError>;
    /// Local full-text search over issues (FTS5). Returns issue ids, best first.
    fn search(&mut self, query: &str, limit: usize) -> Result<Vec<Uuid>, LocalStoreError>;
    /// The same over the comments held here, best first.
    fn search_comments(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<CommentHit>, LocalStoreError>;
}
