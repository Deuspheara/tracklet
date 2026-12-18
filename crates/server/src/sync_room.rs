//! Room for changes sync clients have sent and the engine has not applied. They are kept in
//! memory until then, so what they cost there is counted, per account and for the process.
//!
//! Owns: `SyncRoom`, `Room`, the limits. Must not: read sockets or apply changes.
use model::{Fields, MAX_OPS_PER_TX, Value, meta};
use parking_lot::Mutex;
use protocol::{Op, Transaction};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

/// Above the largest change the codec reads, so that one alone always fits.
const ACCOUNT_BYTES: usize = 80 << 20;
/// What the accounts share.
const SERVER_BYTES: usize = 2 * ACCOUNT_BYTES;
/// What each account may hold beside the shared room, so that a full one does not at once stop
/// ordinary edits.
const RESERVE_BYTES: usize = 512 << 10;
/// What the process keeps for those reserves, all accounts together.
const RESERVED_BYTES: usize = 64 * RESERVE_BYTES;
/// What a change costs at least, however short.
const MIN_BYTES: usize = 4 << 10;
/// What an operation or a field takes in memory beside its own text.
const ENTRY_BYTES: usize = 128;

pub struct SyncRoom {
    server: Arc<Semaphore>,
    reserved: Arc<Semaphore>,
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
    /// Held when the room is from the account's reserve.
    _reserve: Option<OwnedSemaphorePermit>,
    /// From what the process keeps for the reserves, or from what accounts share.
    _process: OwnedSemaphorePermit,
    /// Declared after the reserve so it is given back last: until then the account is in use.
    _account: OwnedSemaphorePermit,
    /// Why the change can never be taken: it is to be answered with this, not applied.
    pub refused: Option<&'static str>,
}

impl Default for SyncRoom {
    fn default() -> Self {
        SyncRoom {
            server: Arc::new(Semaphore::new(SERVER_BYTES)),
            reserved: Arc::new(Semaphore::new(RESERVED_BYTES)),
            accounts: Mutex::default(),
        }
    }
}

impl SyncRoom {
    /// Room for `tx`; `None` while the account or the process has too little, to be asked
    /// again later. A change no retry would let in gets room with `refused` set, its
    /// operations dropped.
    pub fn take(&self, account: Uuid, tx: &mut Transaction) -> Option<Room> {
        let refused = refusal(tx);
        if refused.is_some() {
            tx.ops = Vec::new();
        }
        let bytes = u32::try_from(cost(tx)).ok()?;
        let account = self.account(account);
        let own = account.all.try_acquire_many_owned(bytes).ok()?;
        let reserved = account.reserve.try_acquire_many_owned(bytes).ok();
        let reserved = reserved.and_then(|reserve| {
            let process = self.reserved.clone().try_acquire_many_owned(bytes).ok()?;
            Some((Some(reserve), process))
        });
        let (reserve, process) = match reserved {
            Some(taken) => taken,
            None => (
                None,
                self.server.clone().try_acquire_many_owned(bytes).ok()?,
            ),
        };
        Some(Room {
            _account: own,
            _reserve: reserve,
            _process: process,
            refused,
        })
    }

    fn account(&self, account: Uuid) -> Account {
        let mut accounts = self.accounts.lock();
        // Forget the accounts nobody uses. A change being taken or held keeps a second
        // handle on `all`, and handles are only made under this lock.
        if accounts.len() > 10_000 {
            accounts.retain(|_, a| Arc::strong_count(&a.all) > 1);
        }
        accounts.entry(account).or_default().clone()
    }
}

/// Why `tx` can never be taken, if so. Sending it again would not help, and a silent close
/// would have the client do that for ever.
fn refusal(tx: &Transaction) -> Option<&'static str> {
    if tx.ops.len() > MAX_OPS_PER_TX {
        return Some("too many operations");
    }
    // More fields than the model has: some are unknown, which the engine refuses too.
    let crowded = tx.ops.iter().any(|op| match op {
        Op::Insert { model, fields, .. } | Op::Update { model, fields, .. } => {
            fields.len() > meta(*model).fields.len()
        }
        _ => false,
    });
    if crowded {
        return Some("too many fields");
    }
    (cost(tx) > ACCOUNT_BYTES).then_some("change too large")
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
        let many = change((0..700_000).map(|i| (i.to_string(), Value::Null)));
        assert!(cost(&many) > ACCOUNT_BYTES);
    }

    #[test]
    fn a_change_that_can_never_be_taken_is_not_kept() {
        let room = SyncRoom::default();
        let mut long = text(1 << 20);
        long.ops = vec![long.ops[0].clone(); MAX_OPS_PER_TX + 50];
        let fields = meta(ModelKind::Team).fields.len() + 1;
        let crowded = change((0..fields).map(|i| (i.to_string(), Value::Null)));
        for mut tx in [long, crowded] {
            let held = room.take(Uuid::nil(), &mut tx).expect("room to answer it");
            assert!(held.refused.is_some());
            assert!(tx.ops.is_empty());
        }
    }

    /// An installed app's largest change: every operation filled with all of its model's fields.
    #[test]
    fn a_change_with_every_field_of_its_model_is_taken() {
        for &model in ModelKind::ALL {
            let fields: Fields = meta(model)
                .fields
                .iter()
                .map(|f| (f.name.to_string(), Value::Str("a".repeat(100))))
                .collect();
            let op = Op::Update {
                model,
                id: Uuid::nil(),
                fields,
            };
            let mut tx = sync_server::transaction(vec![op; MAX_OPS_PER_TX]);
            let held = SyncRoom::default().take(Uuid::nil(), &mut tx);
            assert_eq!(held.expect("room").refused, None, "{model:?}");
        }
    }

    #[test]
    fn what_accounts_hold_in_reserve_is_counted_for_the_process() {
        let room = SyncRoom::default();
        let all = room.server.available_permits() as u32;
        let _full = room.server.clone().try_acquire_many_owned(all).unwrap();
        let held: Vec<Room> = (0..200u128)
            .filter_map(|i| room.take(Uuid::from_u128(i), &mut text(500 << 10)))
            .collect();
        assert!(!held.is_empty(), "an ordinary edit still fits");
        assert!(held.len() < 200, "the reserves have an end");
    }

    #[test]
    fn an_account_being_served_is_not_forgotten() {
        let room = SyncRoom::default();
        let id = Uuid::from_u128(1);
        // Handed out, nothing taken from it yet.
        let served = room.account(id);
        for i in 0..10_001u128 {
            room.account(Uuid::from_u128(100 + i));
        }
        assert!(Arc::ptr_eq(&served.all, &room.account(id).all));
    }
}
