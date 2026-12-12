//! The web API's read model: every row of a workspace in memory, brought up to date from the
//! sync log before each read.
//!
//! Rows are stored as binary blobs, so SQL cannot filter or sort them; loading a whole workspace
//! per request would not carry a browser app. Before a read, the cache looks at where the
//! workspace's log stands and fetches only the rows the log names since the point it holds. That
//! is one small statement when nothing changed, it is correct on every replica without listening
//! to the bus, and a write is visible to the very next read.
//!
//! Readers do not queue behind each other. A look answers every reader that was already waiting
//! when it started (never one that came later: it might miss that reader's last write), so any
//! number of them cost at most the look in flight and one more. Bringing the rows up to date has
//! a lock of its own, which a reader takes only when what is held is older than its look.
//!
//! Metrics: `tracklet_read_cache_total{outcome}` (`unchanged`, `replayed`, `loaded`, and
//! `shared` when another reader brought the rows up to date meanwhile),
//! `tracklet_read_cache_wait_seconds` (the time a read waits for the workspace to be current),
//! `tracklet_read_cache_bytes`, `tracklet_read_cache_workspaces` and
//! `tracklet_read_cache_evictions_total`.
//! A snapshot also keeps what lookups need (`index`), so that a screen about one thing does not
//! read every row of a kind.
//!
//! The copies are held to a limit of memory, as estimated from their rows: past it, the workspace
//! read longest ago is dropped and loaded again when next asked for. The one being read is kept
//! even if it is larger than the limit alone, or every read of it would load it.
//! Owns: `ReadCache`, `Snapshot`, `Entry`. Not allowed: permissions (see `workspace`), writes.
mod index;
#[cfg(test)]
mod tests;

use index::Indexes;
pub use index::Key;
use model::{ModelKind, Row, Value, richtext};
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use sync_server::{PgStore, Store, StoreResult};
use uuid::Uuid;

/// More log entries than this since the last read: loading everything again is cheaper than
/// replaying them.
const REPLAY_MAX: i64 = 200;

/// What a row costs in memory besides its values, and what each of its fields does: its name,
/// its place in the row's map, the indexes and the lower-cased text kept beside rich text.
/// Measured on seeded workspaces of 1,700 and 16,000 rows, within a few percent.
const ROW_BYTES: usize = 200;
const FIELD_BYTES: usize = 150;

fn bytes_of(row: &Row) -> usize {
    let values = row.fields.values().map(|value| match value {
        Value::Str(text) => text.len(),
        Value::Bytes(bytes) => bytes.len(),
        Value::Ids(ids) => ids.len() * size_of::<Uuid>(),
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Id(_) => 0,
    });
    ROW_BYTES + row.fields.len() * FIELD_BYTES + values.sum::<usize>()
}

/// One cached row.
pub struct Entry {
    pub row: Row,
    plain: OnceLock<String>,
}

impl Entry {
    pub(super) fn new(row: Row) -> Arc<Entry> {
        Arc::new(Entry {
            row,
            plain: OnceLock::new(),
        })
    }

    /// The lower-cased plain text of the row's rich text (an issue's description, a comment's
    /// body), decoded once per row version. Empty for rows without any.
    pub fn plain_text(&self) -> &str {
        self.plain.get_or_init(|| {
            let field = match self.row.model {
                ModelKind::Issue => "description",
                ModelKind::Comment => "body",
                _ => return String::new(),
            };
            match self.row.get(field) {
                Some(Value::Bytes(b)) => richtext::to_plain(b).to_lowercase(),
                _ => String::new(),
            }
        })
    }
}

type Table = HashMap<Uuid, Arc<Entry>>;

/// When each issue last changed and got its status, which the server keeps beside the issues.
/// Of every issue, whoever asks: look one up only once its reader may see it.
#[derive(Default)]
pub struct Times {
    pub updated: HashMap<Uuid, i64>,
    pub since: HashMap<Uuid, i64>,
}

/// A workspace as of one sync id. Tables are shared between versions until they change, and so is
/// what is worked out from them.
#[derive(Clone, Default)]
pub struct Snapshot {
    pub cursor: i64,
    tables: HashMap<ModelKind, Arc<Table>>,
    /// Which full load this version grew from, and how often each kind has changed since.
    lineage: Uuid,
    versions: HashMap<ModelKind, u64>,
    indexes: Indexes,
    times: OnceLock<Arc<Times>>,
    /// The memory the rows take, estimated (`bytes_of`).
    bytes: usize,
}

impl Snapshot {
    pub fn from_rows(cursor: i64, rows: Vec<Row>) -> Snapshot {
        let mut tables: HashMap<ModelKind, Table> = HashMap::new();
        let mut bytes = 0;
        for r in rows {
            bytes += bytes_of(&r);
            tables
                .entry(r.model)
                .or_default()
                .insert(r.id, Entry::new(r));
        }
        Snapshot {
            cursor,
            tables: tables.into_iter().map(|(k, t)| (k, Arc::new(t))).collect(),
            lineage: Uuid::now_v7(),
            bytes,
            ..Snapshot::default()
        }
    }

    pub fn entries(&self, model: ModelKind) -> impl Iterator<Item = &Entry> {
        self.tables
            .get(&model)
            .into_iter()
            .flat_map(|t| t.values().map(AsRef::as_ref))
    }

    /// The rows of `model` as kept, for a reader that holds on to some of them.
    pub fn shared(&self, model: ModelKind) -> impl Iterator<Item = &Arc<Entry>> {
        self.tables.get(&model).into_iter().flat_map(|t| t.values())
    }

    pub fn entry(&self, model: ModelKind, id: Uuid) -> Option<&Entry> {
        self.tables.get(&model)?.get(&id).map(AsRef::as_ref)
    }

    /// With `version`, names the rows of a kind: two snapshots saying the same of both hold the
    /// same of them. Rows loaded afresh are of another lineage, whatever they hold.
    pub fn lineage(&self) -> Uuid {
        self.lineage
    }

    pub fn version(&self, model: ModelKind) -> u64 {
        self.versions.get(&model).copied().unwrap_or(0)
    }

    /// The rows of `model` whose `field` holds `key`, in no particular order.
    pub fn matching(
        &self,
        model: ModelKind,
        field: &'static str,
        key: Key,
    ) -> impl Iterator<Item = &Entry> {
        let rows = self.entries(model).map(|e| &e.row);
        let ids = self.indexes.find(model, field, key, rows);
        (0..ids.len()).filter_map(move |at| self.entry(model, ids[at]))
    }

    /// Worked out once for each version of the rows it comes from.
    pub fn issue_times(&self) -> Arc<Times> {
        let read = || {
            let mut times = Times::default();
            for entry in self.entries(ModelKind::IssueActivity) {
                if let Some(issue) = entry.row.id_field("issue_id") {
                    times.updated.insert(issue, entry.row.int("updated_at"));
                    times.since.insert(issue, entry.row.int("state_since"));
                }
            }
            Arc::new(times)
        };
        self.times.get_or_init(read).clone()
    }

    fn set(&mut self, model: ModelKind, id: Uuid, row: Option<Row>) {
        let old = self.tables.get(&model).and_then(|t| t.get(&id));
        let old = old.map(|e| &e.row);
        self.indexes.moved(model, id, old, row.as_ref());
        self.bytes -= old.map_or(0, bytes_of);
        self.bytes += row.as_ref().map_or(0, bytes_of);
        *self.versions.entry(model).or_default() += 1;
        if model == ModelKind::IssueActivity {
            self.times = OnceLock::new();
        }
        let table = Arc::make_mut(self.tables.entry(model).or_default());
        match row {
            Some(r) => table.insert(id, Entry::new(r)),
            None => table.remove(&id),
        };
    }
}

/// What a look at the log found.
#[derive(Clone, Copy)]
struct Look {
    /// When it started, in the order of `Space::order`.
    started: u64,
    cursor: i64,
    /// Entries up to here are compacted away.
    min_retained: i64,
}

/// One cached workspace.
#[derive(Default)]
struct Space {
    /// Orders the arrival of readers and the start of looks.
    order: AtomicU64,
    /// The last finished look, locked while the next is made.
    look: tokio::sync::Mutex<Option<Look>>,
    held: RwLock<Option<Arc<Snapshot>>>,
    /// Locked by the one reader that brings `held` up to date.
    refresh: tokio::sync::Mutex<()>,
    /// When it was last read, in the order of `ReadCache::reads`.
    used: AtomicU64,
}

impl Space {
    fn held(&self) -> Option<Arc<Snapshot>> {
        self.held.read().clone()
    }

    fn bytes(&self) -> usize {
        self.held.read().as_ref().map_or(0, |s| s.bytes)
    }

    fn held_at_least(&self, cursor: i64) -> Option<Arc<Snapshot>> {
        self.held().filter(|s| s.cursor >= cursor)
    }

    /// Where the log stood at some moment after this call began.
    async fn look(&self, store: &PgStore, ws: Uuid) -> StoreResult<Look> {
        let arrived = self.order.fetch_add(1, Ordering::SeqCst);
        let mut last = self.look.lock().await;
        if let Some(look) = *last
            && look.started > arrived
        {
            return Ok(look);
        }
        let started = self.order.fetch_add(1, Ordering::SeqCst);
        let (cursor, min_retained) = store.log_position(ws).await?;
        // The log never goes back: the database has been replaced under the server.
        if last.is_some_and(|before| cursor < before.cursor) {
            *self.held.write() = None;
        }
        let look = Look {
            started,
            cursor,
            min_retained,
        };
        *last = Some(look);
        Ok(look)
    }
}

/// The cached workspaces of this server process.
pub struct ReadCache {
    spaces: Mutex<HashMap<Uuid, Arc<Space>>>,
    /// The memory the held rows may take.
    limit: usize,
    reads: AtomicU64,
}

impl ReadCache {
    pub fn new(limit: usize) -> ReadCache {
        ReadCache {
            spaces: Mutex::default(),
            limit,
            reads: AtomicU64::new(0),
        }
    }

    /// How many workspaces are held and the memory their rows take, estimated.
    pub fn usage(&self) -> (usize, usize) {
        let spaces = self.spaces.lock();
        let sizes = spaces.values().map(|s| s.bytes()).filter(|b| *b > 0);
        sizes.fold((0, 0), |(count, bytes), more| (count + 1, bytes + more))
    }

    /// Drop the workspaces read longest ago, never `kept`, until the rest fits.
    fn trim(&self, kept: Uuid) {
        let mut spaces = self.spaces.lock();
        let mut held: usize = spaces.values().map(|s| s.bytes()).sum();
        while held > self.limit {
            let oldest = spaces
                .iter()
                .filter(|(id, space)| **id != kept && space.bytes() > 0)
                .min_by_key(|(_, space)| space.used.load(Ordering::Relaxed))
                .map(|(id, _)| *id);
            let Some(dropped) = oldest.and_then(|id| spaces.remove(&id)) else {
                break;
            };
            // A read under way keeps its rows until it is answered.
            held = held.saturating_sub(dropped.bytes());
            metrics::counter!("tracklet_read_cache_evictions_total").increment(1);
        }
        let workspaces = spaces.values().filter(|s| s.bytes() > 0).count();
        metrics::gauge!("tracklet_read_cache_bytes").set(held as f64);
        metrics::gauge!("tracklet_read_cache_workspaces").set(workspaces as f64);
    }

    /// Drop what is held of `ws`: it is being deleted (`erase_workspace`).
    pub fn forget(&self, ws: Uuid) {
        self.spaces.lock().remove(&ws);
    }

    /// The workspace as it was last read, however long ago; `None` when it is not in memory.
    pub fn held(&self, ws: Uuid) -> Option<Arc<Snapshot>> {
        self.spaces.lock().get(&ws)?.held()
    }

    /// The workspace as of now: everything committed before this call is in it.
    pub async fn current(&self, store: &PgStore, ws: Uuid) -> StoreResult<Arc<Snapshot>> {
        let asked = Instant::now();
        let space = self.spaces.lock().entry(ws).or_default().clone();
        let read = self.reads.fetch_add(1, Ordering::Relaxed);
        space.used.store(read, Ordering::Relaxed);
        let look = space.look(store, ws).await?;
        if let Some(snap) = space.held_at_least(look.cursor) {
            return Ok(answered("unchanged", asked, snap));
        }
        let _refreshing = space.refresh.lock().await;
        if let Some(snap) = space.held_at_least(look.cursor) {
            return Ok(answered("shared", asked, snap));
        }
        let replayed = match space.held() {
            Some(snap) => replay(store, ws, &snap, look).await?,
            None => None,
        };
        let (outcome, next) = match replayed {
            Some(next) => ("replayed", next),
            None => {
                let (cursor, rows) = store.everything(ws).await?;
                ("loaded", Snapshot::from_rows(cursor, rows))
            }
        };
        let next = Arc::new(next);
        *space.held.write() = Some(next.clone());
        // Only now has the cache grown.
        self.trim(ws);
        Ok(answered(outcome, asked, next))
    }
}

/// Count how a read was served and how long it waited.
fn answered(outcome: &'static str, asked: Instant, snap: Arc<Snapshot>) -> Arc<Snapshot> {
    metrics::counter!("tracklet_read_cache_total", "outcome" => outcome).increment(1);
    metrics::histogram!("tracklet_read_cache_wait_seconds").record(asked.elapsed().as_secs_f64());
    snap
}

/// `snap` brought up to what `look` saw with two statements, whatever changed, or `None` when
/// only a full load will do.
async fn replay(
    store: &PgStore,
    ws: Uuid,
    snap: &Snapshot,
    look: Look,
) -> StoreResult<Option<Snapshot>> {
    let behind = look.cursor - snap.cursor;
    if !(0..=REPLAY_MAX).contains(&behind) || snap.cursor < look.min_retained {
        return Ok(None);
    }
    let actions = store
        .actions(ws, snap.cursor, look.cursor, REPLAY_MAX as usize)
        .await?;
    // Sync ids are consecutive: fewer entries means some were compacted since the look.
    if actions.len() as i64 != behind {
        return Ok(None);
    }
    let changed: HashSet<(ModelKind, Uuid)> =
        actions.iter().map(|a| (a.model, a.model_id)).collect();
    let changed: Vec<(ModelKind, Uuid)> = changed.into_iter().collect();
    // The stored row is the truth; a row written again since the look is simply newer, and the
    // next replay reads it once more.
    let mut stored: HashMap<(ModelKind, Uuid), Row> = store
        .rows(ws, &changed)
        .await?
        .into_iter()
        .map(|r| ((r.model, r.id), r))
        .collect();
    let mut next = snap.clone();
    for (model, id) in changed {
        // Absent from the answer: deleted.
        next.set(model, id, stored.remove(&(model, id)));
    }
    next.cursor = look.cursor;
    Ok(Some(next))
}
