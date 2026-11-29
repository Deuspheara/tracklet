//! Client sync engine: object pool, indexes, live queries, optimistic transactions with rebase
//! and rollback, outbox, gap repair, lazy loading. Runtime-agnostic (no tokio, no GPUI).
mod apply;
mod core;
mod latency;
mod live_query;
mod loader;
mod local_store;
mod pool;
#[cfg(feature = "runtime")]
pub mod runtime;

pub use apply::*;
pub use core::*;
pub use latency::LatencyStats;
pub use live_query::LiveQuery;
pub use loader::*;
pub use local_store::*;
pub use pool::*;
