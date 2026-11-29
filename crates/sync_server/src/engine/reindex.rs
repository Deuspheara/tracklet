//! Maintenance: rebuild the secondary index (`entity_refs`) from the rows themselves.
//!
//! Servers before the `PgStore::put` fix dropped a row's unchanged references on every update, so
//! `find` / `by_index` (cascades, lazy loads, memberships) no longer saw updated rows. Writing a
//! row again restores its references; clients see no change, so nothing is logged.
//! Owns: `Engine::reindex`. Entry points: the server, once, at start (`server::reindex`).
use super::{Engine, EngineError};
use uuid::Uuid;

impl Engine {
    /// Rewrite every row of `ws` under its write lock; returns how many rows were rewritten.
    pub async fn reindex(&self, ws: Uuid) -> Result<usize, EngineError> {
        let mut st = self.store.begin(ws).await?;
        st.lock().await?;
        let rows = st.all().await?;
        let n = rows.len();
        for row in rows {
            st.put(row).await?;
        }
        st.commit().await?;
        Ok(n)
    }
}
