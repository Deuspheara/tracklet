//! Browser local store: one IndexedDB database per (profile, account, workspace) holding the
//! rows, the sync cursor, the outbox and the UI snapshot, with an in-memory issue search.
//!
//! With several tabs on one workspace, the tab holding the database's lock writes the synced
//! data; the others keep theirs in memory (and write only their own unsent changes) until the
//! lock comes to them.
//!
//! Owns: `WebStore` / `WebHandle` (the `LocalStore` the sync runtime writes to, like
//! `store_sqlite`), `delete_database`, `has_unsent`. `search` is the index behind
//! `LocalStore::search` and builds everywhere, as does `stored` (what the entries mean at open)
//! under test; the rest only on wasm.
//! Invariants: one batch is one IndexedDB transaction, and only one tab writes rows and cursor,
//! so the cursor never gets ahead of its rows. Opening never deletes an unsent change.
pub mod search;

#[cfg(target_family = "wasm")]
mod idb;
#[cfg(target_family = "wasm")]
mod lock;
#[cfg(target_family = "wasm")]
mod store;
#[cfg(any(test, target_family = "wasm"))]
mod stored;
#[cfg(target_family = "wasm")]
pub use store::*;
