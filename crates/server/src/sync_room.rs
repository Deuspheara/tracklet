//! Room for changes sync clients have sent and the engine has not applied. They are kept in
//! memory until then, so what they cost there is counted, per account and for the process.
//!
//! Owns: `SyncRoom`, `Room`, the limits. Must not: read sockets or apply changes.
use model::{Fields, MAX_OPS_PER_TX, ModelKind, Value};
use parking_lot::Mutex;
use protocol::{Op, Transaction};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

/// Above the largest change the codec reads, so that one alone always fits.
const ACCOUNT_BYTES: usize = 80 << 20;
const SERVER_BYTES: usize = 2 * ACCOUNT_BYTES;
/// What each account may hold even when the process is full, so that others cannot stop its
/// ordinary edits.
const RESERVE_BYTES: usize = 512 << 10;
/// What a change costs at least, however short.
const MIN_BYTES: usize = 4 << 10;
/// What an operation or a field takes in memory beside its own text.
const ENTRY_BYTES: usize = 128;

pub struct SyncRoom {
    server: Arc<Semaphore>,
    accounts: Mutex<HashMap<Uuid, Account>>,
}

#[derive(Clone)]
struct Account {
    all: Arc<Semaphore>,
    reserve: Arc<Semaphore>,
}

impl Default for Account {
    fn default() -> Self {
        Account {
            all: Arc::new(Semaphore::new(ACCOUNT_BYTES)),
            reserve: Arc::new(Semaphore::new(RESERVE_BYTES)),
        }
    }
}

/// The room one change takes, given back when dropped.
pub struct Room {
    _account: OwnedSemaphorePermit,
    /// From the account's reserve or from the process.
    _process: OwnedSemaphorePermit,
}

impl Default for SyncRoom {
    fn default() -> Self {
        SyncRoom {
            server: Arc::new(Semaphore::new(SERVER_BYTES)),
            accounts: Mutex::default(),
        }
    }
}

impl SyncRoom {
    /// Room for `tx`; `None` while the account or the process has too little, and always for
    /// one that costs more than an account may hold.
    pub fn take(&self, account: Uuid, tx: &mut Transaction) -> Option<Room> {
        // The engine refuses such a change whatever is in it: nothing of it is worth keeping.
        if tx.ops.len() > MAX_OPS_PER_TX {
            let id = Uuid::nil();
            let model = ModelKind::Workspace;
            tx.ops = vec![Op::Delete { model, id }; MAX_OPS_PER_TX + 1];
        }
        let bytes = u32::try_from(cost(tx)).ok()?;
        let account = self.account(account);
        let own = account.all.try_acquire_many_owned(bytes).ok()?;
        let process = account.reserve.try_acquire_many_owned(bytes);
        let process = process.or_else(|_| self.server.clone().try_acquire_many_owned(bytes));
        Some(Room {
            _account: own,
            _process: process.ok()?,
        })
    }

    fn account(&self, account: Uuid) -> Account {
        let mut accounts = self.accounts.lock();
        // Forget the accounts that hold nothing.
        if accounts.len() > 10_000 {
            accounts.retain(|_, a| a.all.available_permits() < ACCOUNT_BYTES);
        }
        accounts.entry(account).or_default().clone()
    }
}

/// About what `tx` takes in memory. Many tiny fields weigh far more there than as sent.
fn cost(tx: &Transaction) -> usize {
    let value = |v: &Value| match v {
        Value::Str(s) => s.len(),
        Value::Bytes(b) => b.len(),
        Value::Ids(ids) => ids.len() * size_of::<Uuid>(),
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Id(_) => 0,
    };
    let fields = |f: &Fields| -> usize {
        let each = f.iter().map(|(k, v)| ENTRY_BYTES + k.len() + value(v));
        each.sum()
    };
    let ops = tx.ops.iter().map(|op| {
        ENTRY_BYTES
            + match op {
                Op::Insert { fields: f, .. } | Op::Update { fields: f, .. } => fields(f),
                Op::LoroUpdate { field, update, .. } => field.len() + update.len(),
                Op::Delete { .. } | Op::Archive { .. } | Op::Unarchive { .. } => 0,
            }
    });
    MIN_BYTES + ops.sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::ModelKind;

    fn change(fields: impl IntoIterator<Item = (String, Value)>) -> Transaction {
        sync_server::transaction(vec![Op::Update {
            model: ModelKind::Team,
            id: Uuid::nil(),
            fields: fields.into_iter().collect(),
        }])
    }

    fn text(bytes: usize) -> Transaction {
        change([("name".to_string(), Value::Str("a".repeat(bytes)))])
    }

    #[test]
    fn an_account_and_the_process_hold_no_more_than_their_room() {
        let room = SyncRoom::default();
        let [a, b, c] = [1, 2, 3].map(Uuid::from_u128);
        let big = text(64 << 20);
        let small = || text(100);
        let held = room
            .take(a, &mut big.clone())
            .expect("the largest change the codec reads");
        assert!(
            room.take(a, &mut text(16 << 20)).is_none(),
            "the account is full"
        );
        let other = room.take(b, &mut big.clone()).expect("room left");
        assert!(
            room.take(c, &mut big.clone()).is_none(),
            "the process is full"
        );
        assert!(
            room.take(c, &mut small()).is_some(),
            "an ordinary edit still fits"
        );
        drop(held);
        assert!(room.take(c, &mut big.clone()).is_some(), "given back");
        drop(other);
    }

    #[test]
    fn many_tiny_fields_count_for_what_they_take_in_memory() {
        let room = SyncRoom::default();
        let many = change((0..700_000).map(|i| (i.to_string(), Value::Null)));
        assert!(room.take(Uuid::nil(), &mut many.clone()).is_none());
    }

    #[test]
    fn a_change_the_engine_refuses_anyway_is_not_kept() {
        let mut tx = text(1 << 20);
        tx.ops = vec![tx.ops[0].clone(); MAX_OPS_PER_TX + 50];
        assert!(SyncRoom::default().take(Uuid::nil(), &mut tx).is_some());
        assert!(cost(&tx) < 64 << 10);
    }
}
