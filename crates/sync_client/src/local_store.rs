use crate::PersistBatch;
#[cfg(feature = "runtime")]
use crate::{ClientCore, loader::BatchLoader};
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
    /// Unsent changes kept in the database but not replayed: another workspace's, or written in
    /// a form this build cannot read (with those made after it). The person is told; nothing
    /// deletes them.
    pub held: usize,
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
    /// Rows and metadata, or `None` for an empty database. After a schema change the rows and
    /// cursor are gone but the unsent changes are still returned.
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

/// Hydrate a new client from its database; returns what the person must be told.
#[cfg(feature = "runtime")]
pub(crate) fn restore(
    store: &mut dyn LocalStore,
    core: &mut ClientCore,
    loader: &mut BatchLoader,
) -> Vec<String> {
    match store.load() {
        Ok(Some(st)) => {
            for (m, f, v) in st.loaded_keys {
                loader.mark_loaded(m, &f, v);
            }
            core.hydrate(st.rows, st.cursor, st.groups, st.outbox);
            // hydration is not new information: nothing to persist
            let _ = core.take_persist();
            if st.held > 0 {
                return vec![format!("Unsent changes kept aside: {}", st.held)];
            }
        }
        Ok(None) => {}
        Err(e) => tracing::warn!(error = %e, "local store load failed; starting empty"),
    }
    vec![]
}
