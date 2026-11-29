//! Shared fixture building blocks: fixed clock, `Fixture` handle, id helper, `Ids` bundle, row setters.
//!
//! Owns: `FIXED_NOW_MS`, `DAY`, `Fixture`, `id`, `Ids`, `set`, `Spec`, `studio_iid`.
//! Not allowed: scene-specific data (see the sibling scene files).
use model::*;
use store_sqlite::SqliteStore;
use sync_client::runtime::SyncHandle;
use uuid::Uuid;

/// 2025-06-16 12:00 UTC.
pub const FIXED_NOW_MS: i64 = 1_750_075_200_000;
pub(super) const DAY: i64 = 86_400_000;

/// Live handles of a fixture workspace; dropping it tears the runtime and store down.
pub struct Fixture {
    pub sync: SyncHandle,
    pub me: Uuid,
    pub _store: SqliteStore,
    pub _rt: tokio::runtime::Runtime,
}

pub(super) fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// Ids of the base workspace entities the Studio scene builders edit.
pub(super) struct Ids<'a> {
    pub(super) eng: Uuid,
    pub(super) des: Uuid,
    pub(super) me: Uuid,
    pub(super) users: &'a [Uuid],
    pub(super) states: &'a [Uuid],
    pub(super) labels: &'a [Uuid],
    pub(super) projects: &'a [Uuid],
}

/// Set one field of an existing row.
pub(super) fn set(rows: &mut [Row], model: ModelKind, rid: Uuid, field: &str, v: Value) {
    if let Some(r) = rows.iter_mut().find(|r| r.model == model && r.id == rid) {
        r.fields.insert(field.into(), v);
    }
}

/// (number, title, state idx, priority, assignee idx, label idx, project idx, parent number, due offset in days)
pub(super) type Spec = (
    i64,
    &'static str,
    usize,
    i64,
    Option<usize>,
    &'static [usize],
    Option<usize>,
    Option<i64>,
    Option<i64>,
);

/// Issue id of Studio issue number `n` (HBR-5 keeps the generic detail id).
pub(super) fn studio_iid(n: i64) -> Uuid {
    if n == 5 {
        id(1000)
    } else {
        id(1100 + n as u128)
    }
}
