//! Server-side sync core: mutation pipeline, per-workspace sync ids, the action log,
//! catch-up, gap repair, sync groups and authorization. Transport-agnostic.
pub mod authz;
pub mod engine;
pub mod memory;
pub mod pg;
pub mod session;
pub mod store;
pub mod testkit;

pub use authz::{Principal, Scope, Scopes};
pub use engine::*;
pub use memory::MemStore;
pub use pg::PgStore;
pub use session::{Session, understood};
pub use store::*;

use protocol::{Op, Transaction};
use uuid::Uuid;

/// The transaction of a change the server makes for someone.
pub fn transaction(ops: Vec<Op>) -> Transaction {
    transaction_as(Uuid::now_v7(), ops)
}

/// The engine applies one `tx_id` once: a caller that may send the same change again gives it
/// the same id.
pub fn transaction_as(tx_id: Uuid, ops: Vec<Op>) -> Transaction {
    Transaction {
        tx_id,
        ops,
        client_ts: 0,
    }
}
