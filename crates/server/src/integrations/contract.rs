//! What the server and the worker agree on: the names of workflows and signals, their ids,
//! inputs and answers. Changing a name or a shape breaks workflows that are running: give a new
//! workflow type a new name instead.
//!
//! Owns: `TASK_QUEUE`, `sync`, `SyncOutcome`, `agent`, `Turn`, `CallStep`.
//! Not allowed: IO.
use serde::{Deserialize, Serialize};

/// The queue our worker serves.
pub const TASK_QUEUE: &str = "tracklet";

/// One long-lived workflow per connection.
pub mod sync {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    pub const WORKFLOW: &str = "ConnectionSync";
    /// Deliveries are waiting to be applied.
    pub const EVENT: &str = "event";
    /// Reconcile now: someone asked, or the connection was just made or restored.
    pub const SYNC_NOW: &str = "sync_now";
    /// The connection is gone.
    pub const STOP: &str = "stop";

    pub fn id(connection: Uuid) -> String {
        format!("sync/{connection}")
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Input {
        pub connection: Uuid,
        /// When the next reconciliation is due (ms since the epoch), carried across
        /// continue-as-new; `None`: at once.
        #[serde(default)]
        pub next_at_ms: Option<u64>,
        /// The provider withdrew the connection: nothing runs until told it is back.
        #[serde(default)]
        pub revoked: bool,
    }
}

/// What a run of applying or reconciling found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SyncOutcome {
    /// Done. `next_in_ms`: how long until the next reconciliation should happen at the latest.
    Done { changed: bool, next_in_ms: u64 },
    /// The provider withdrew the connection: wait to be told it is back.
    Revoked,
    /// The connection no longer exists: nothing more to do.
    Gone,
}

/// One workflow per agent run.
pub mod agent {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    pub const WORKFLOW: &str = "AgentRun";
    /// The run was asked for.
    pub const START: &str = "start";
    /// An approval of the run was decided.
    pub const DECIDED: &str = "decided";
    /// Stop the run.
    pub const CANCEL: &str = "cancel";

    pub fn id(run: Uuid) -> String {
        format!("agent/{run}")
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Input {
        pub run: Uuid,
    }
}

/// What the model's turn asks for next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "turn", rename_all = "snake_case")]
pub enum Turn {
    /// Settle these calls, in order, send their results, and ask again (none: just ask again).
    Calls { calls: Vec<uuid::Uuid> },
    /// The run is over, however it ended.
    Over,
}

/// Where a call stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "snake_case")]
pub enum CallStep {
    /// It is done, refused or given up: there is a result to send.
    Settled,
    /// A person must decide, within this long.
    Waiting { expires_in_ms: u64 },
}
