//! The mutation pipeline.
//!
//! authenticate → idempotency (tx_id) → validate → authorize → write rows →
//! allocate sync_ids → append sync_actions → record tx_id → COMMIT → publish.
//!
//! Everything before COMMIT happens in one storage transaction holding the per-workspace
//! lock, so ids are handed out in commit order and never skip. Publishing is best-effort:
//! gap repair (see `session`) guarantees delivery even if the bus loses the message.
//!
//! This file holds the shared types; `queue` and `pipeline` run transactions, `insert`, `update`,
//! `delete`, `work` and `notify` apply operations, `read` answers what a caller may see.
mod activity;
mod adopt;
mod automations;
mod cycle_add;
mod cycle_preview;
mod delete;
mod descriptions;
mod documents;
mod duplicates;
mod inherit;
mod insert;
mod integrity;
mod moves;
mod notify;
mod ownership;
mod pipeline;
mod queue;
mod reactions;
mod read;
mod recurring;
mod reindex;
mod reminders;
mod repair;
mod restore;
mod team_ops;
mod templates;
mod triage;
mod update;
mod waiting;
mod work;

use crate::authz::{self, Denied, Kind, Principal, Scopes};
use crate::store::*;
pub use adopt::{AdoptReport, Adoption};
pub use automations::{AutomationReport, Preview};
use bus::Bus;
use integrity::never_changes;
use model::*;
use protocol::*;
pub use recurring::NextIssue;
pub use repair::{Finding, RepairReport, UNREADABLE_NOTIFICATION};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
pub use team_ops::default_team_ops;
use tracing::Instrument;
use uuid::Uuid;

pub trait Clock: Send + Sync + 'static {
    fn now_ms(&self) -> i64;
}
pub struct SystemClock;
impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}
/// Deterministic clock for simulation: advances by 1 ms per read.
#[derive(Default)]
pub struct ManualClock(pub AtomicI64);
impl Clock for ManualClock {
    fn now_ms(&self) -> i64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

#[derive(Clone, Debug)]
pub struct AuthCtx {
    pub user_id: Uuid,
    pub workspace_id: Uuid,
    pub scopes: Scopes,
    pub system: bool,
    /// The API token (`api_tokens.id`) the change is sent with, when it is a key's or an app's
    /// rather than the person's own session: the server records it as the change's origin.
    pub token: Option<Uuid>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{0}")]
    BadRequest(String),
    #[error(transparent)]
    Denied(#[from] Denied),
}

pub const SUBJECT_PREFIX: &str = "ws";

/// Upper bound on client transactions applied in one storage transaction.
pub const MAX_BATCH: usize = 64;

#[derive(Clone)]
pub struct Engine {
    pub store: Arc<dyn Store>,
    pub bus: Arc<dyn Bus>,
    pub clock: Arc<dyn Clock>,
    pub codec: Codec,
    /// Largest group commit (1 disables batching; for benchmarks).
    pub max_batch: usize,
    queues: Arc<parking_lot::Mutex<HashMap<Uuid, WsQueue>>>,
}

/// A row a transaction expects to find as it was read: `fields` as they were, or `None` for a
/// row that did not exist.
#[derive(Clone, Debug)]
pub struct Expect {
    pub model: ModelKind,
    pub id: Uuid,
    pub fields: Option<Fields>,
}

/// The refusal of a transaction whose expectation no longer holds.
pub const CHANGED_SINCE: &str = "changed since it was read";

/// The refusal of a key or app that would take what its own account filed out of triage.
pub const NOT_ITS_OWN: &str =
    "an agent does not check its own work: a person takes this out of triage";

/// Whatever a caller counts a queued transaction with: dropped once it has been applied.
pub type Held = Box<dyn Send + Sync>;

struct Job {
    _held: Held,
    ctx: AuthCtx,
    tx: Transaction,
    expect: Vec<Expect>,
    started: std::time::Instant,
    reply: tokio::sync::oneshot::Sender<Result<ServerMsg, EngineError>>,
}

#[derive(Default)]
struct WsQueue {
    jobs: VecDeque<Job>,
    /// A leader is draining this queue.
    running: bool,
}

/// Result of [`Engine::submit`].
pub enum Pending {
    Ready(Option<Result<ServerMsg, EngineError>>),
    Queued {
        rx: tokio::sync::oneshot::Receiver<Result<ServerMsg, EngineError>>,
        inline: Option<(Engine, Uuid)>,
    },
}

impl Pending {
    pub async fn wait(self) -> Result<ServerMsg, EngineError> {
        match self {
            Pending::Ready(r) => r.expect("polled once"),
            Pending::Queued { mut rx, inline } => {
                if let Some((e, ws)) = inline {
                    e.lead(ws).await;
                }
                (&mut rx)
                    .await
                    .unwrap_or_else(|_| Err(StoreError::Other("mutation aborted".into()).into()))
            }
        }
    }
}

/// Why a transaction was refused (becomes a `Nack`).
#[derive(Debug)]
enum Reject {
    Msg(String),
    Store(StoreError),
}
impl From<StoreError> for Reject {
    fn from(e: StoreError) -> Self {
        Reject::Store(e)
    }
}
impl From<Denied> for Reject {
    fn from(e: Denied) -> Self {
        Reject::Msg(e.to_string())
    }
}
impl From<ValidationError> for Reject {
    fn from(e: ValidationError) -> Self {
        Reject::Msg(e.to_string())
    }
}
fn rej<T>(s: impl Into<String>) -> Result<T, Reject> {
    Err(Reject::Msg(s.into()))
}

const HISTORY_FIELDS: &[&str] = &[
    "title",
    "state_id",
    "priority",
    "assignee_id",
    "delegate_agent_id",
    "label_ids",
    "estimate",
    "due_date",
    "parent_id",
    "project_id",
    "cycle_id",
];
pub const NOTIF_ASSIGNED: i64 = 0;
pub const NOTIF_MENTIONED: i64 = 1;
pub const NOTIF_STATUS: i64 = 2;
pub const NOTIF_COMMENT: i64 = 3;

struct Work<'a> {
    tx: &'a mut dyn StoreTx,
    ws: Uuid,
    p: &'a Principal,
    /// Sent with a key or an app's token, not by the person at the app.
    by_key: bool,
    ts: i64,
    tx_id: Uuid,
    drafts: Vec<SyncAction>,
    derived: u32,
    touched: BTreeMap<Uuid, Vec<Uuid>>,
    moves: moves::Moves,
}

impl Engine {
    pub fn new(store: Arc<dyn Store>, bus: Arc<dyn Bus>, clock: Arc<dyn Clock>) -> Self {
        Engine {
            store,
            bus,
            clock,
            codec: Codec::default(),
            max_batch: MAX_BATCH,
            queues: Default::default(),
        }
    }
}

pub fn principal_from(ctx: &AuthCtx, memberships: &[Row]) -> Principal {
    let (groups, role) = authz::groups_from_memberships(ctx.workspace_id, ctx.user_id, memberships);
    Principal {
        user_id: ctx.user_id,
        workspace_id: ctx.workspace_id,
        groups,
        role,
        scopes: ctx.scopes,
        system: ctx.system,
    }
}
