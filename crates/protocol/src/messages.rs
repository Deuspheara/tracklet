use model::{Fields, ModelKind, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A client-originated operation inside a transaction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Insert {
        model: ModelKind,
        id: Uuid,
        fields: Fields,
    },
    /// Scalar fields only; last writer wins per field in server order.
    Update {
        model: ModelKind,
        id: Uuid,
        fields: Fields,
    },
    /// Loro update bytes merged into a rich-text field.
    LoroUpdate {
        model: ModelKind,
        id: Uuid,
        field: String,
        #[serde(with = "serde_bytes")]
        update: Vec<u8>,
    },
    Delete {
        model: ModelKind,
        id: Uuid,
    },
    Archive {
        model: ModelKind,
        id: Uuid,
    },
    Unarchive {
        model: ModelKind,
        id: Uuid,
    },
}

impl Op {
    pub fn target(&self) -> (ModelKind, Uuid) {
        match self {
            Op::Insert { model, id, .. }
            | Op::Update { model, id, .. }
            | Op::LoroUpdate { model, id, .. }
            | Op::Delete { model, id }
            | Op::Archive { model, id }
            | Op::Unarchive { model, id } => (*model, *id),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub tx_id: Uuid,
    pub ops: Vec<Op>,
    /// Client wall clock (ms), informational only.
    #[serde(default)]
    pub client_ts: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Insert,
    Update,
    Delete,
    Archive,
    Unarchive,
    /// A change in access for a user (data: `user_id`, `gained`, `lost`).
    Covering,
}

/// One entry of the per-workspace sync-action log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncAction {
    pub sync_id: i64,
    pub model: ModelKind,
    pub model_id: Uuid,
    pub action: Action,
    /// Insert: all fields. Update: changed fields only (Loro fields carry update bytes).
    /// Archive/Unarchive: `archived_at`. Covering: access change.
    pub data: Fields,
    /// Groups the *resulting* row belongs to (the visibility of this action).
    pub groups: Vec<Uuid>,
    /// Groups of the resulting row when they differ from `groups` (visibility change,
    /// where `groups` is the union of old and new so both audiences hear about it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub row_groups: Vec<Uuid>,
    pub tx_id: Uuid,
    pub actor_id: Uuid,
    /// Server commit timestamp (ms since epoch).
    pub ts: i64,
}

/// A contiguous range of the workspace log, already filtered to the receiver's groups.
/// The range lets the receiver advance its cursor even if `actions` is empty,
/// and detect holes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Packet {
    pub from_sync_id: i64,
    pub to_sync_id: i64,
    pub actions: Vec<SyncAction>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClientMsg {
    Hello {
        protocol_version: u32,
        schema_hash: u64,
        last_sync_id: i64,
        client_id: Uuid,
        token: String,
    },
    Tx(Transaction),
    /// Request a missing range (gap repair over the socket).
    Range {
        from_exclusive: i64,
        to_inclusive: i64,
    },
    Ping(u64),
    Presence(Presence),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RejectReason {
    ProtocolMismatch,
    SchemaMismatch,
    Unauthorized,
    /// `last_sync_id` is older than the retained log: bootstrap again.
    NeedBootstrap,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome {
        server_sync_id: i64,
        sync_groups: Vec<Uuid>,
        min_retained_sync_id: i64,
        user_id: Uuid,
    },
    Reject {
        reason: RejectReason,
        min_protocol_version: u32,
    },
    Ack {
        tx_id: Uuid,
        sync_id: i64,
    },
    Nack {
        tx_id: Uuid,
        error: String,
    },
    Delta(Packet),
    /// Rows for a newly gained group, valid as of `at_sync_id` (partial bootstrap, in-stream).
    /// `covering_sync_id` names the Covering action that granted the group: clients install the
    /// snapshot only once that action has been applied, whatever the arrival order.
    GroupSnapshot {
        group: Uuid,
        at_sync_id: i64,
        covering_sync_id: i64,
        rows: Vec<Row>,
    },
    /// Catch-up finished; live push follows.
    Live {
        sync_id: i64,
    },
    Pong(u64),
    /// Heartbeat companion: the workspace's latest sync_id, so a client whose last packets were
    /// lost can notice and request the range without waiting for the next write.
    Tip {
        sync_id: i64,
    },
    Presence(Presence),
}

/// How often someone with an issue open says so again while nothing about it changes.
pub const PRESENCE_BEAT_SECS: u64 = 20;
/// How long one announcement stands without another: past two beats.
pub const PRESENCE_TTL_SECS: u64 = 45;
/// How long "is typing" stands after the announcement that said it.
pub const PRESENCE_TYPING_SECS: u64 = 8;

/// Ephemeral state: never persisted, no ordering guarantees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Presence {
    pub user_id: Uuid,
    pub issue_id: Option<Uuid>,
    #[serde(default)]
    pub typing: bool,
    #[serde(default)]
    pub cursor: Option<u32>,
}

/// Bootstrap framing for `GET /sync/bootstrap`. Each frame is length-prefixed on the wire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BootstrapFrame {
    Rows(Vec<Row>),
    /// Last frame: the client validates counts before swapping its database in.
    Meta {
        sync_id: i64,
        groups: Vec<Uuid>,
        counts: Vec<(ModelKind, u64)>,
        total: u64,
    },
}

/// Body of `POST /sync/batch`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatchRequest {
    pub keys: Vec<BatchKey>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatchKey {
    pub model: ModelKind,
    pub index_key: String,
    pub value: Uuid,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatchResponse {
    pub rows: Vec<Row>,
}

/// Response of `GET /sync/snapshots`: presigned URLs to per-group snapshots at `sync_id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapshotManifest {
    pub sync_id: i64,
    pub groups: Vec<SnapshotRef>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapshotRef {
    pub group: Uuid,
    pub url: String,
    pub rows: u64,
}
