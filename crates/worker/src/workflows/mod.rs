//! Workflow definitions: deterministic, no IO. A change to what a workflow does while runs of it
//! exist needs a patch (`ctx.patched`) or a new workflow type name, and a replay test.
//!
//! Parts: `sync` (one per connection), `agent` (one per run).
pub mod agent;
pub mod sync;

use std::sync::OnceLock;
use std::time::Duration;

/// How long an activity may go without a heartbeat before Temporal gives it to another worker.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(30);
static HEARTBEAT: OnceLock<Duration> = OnceLock::new();

/// Shortens the heartbeat timeout of the activities this worker schedules, once, before it
/// starts: tests that kill a worker (`ACTIVITY_HEARTBEAT_SECS`) wait seconds, not 30.
pub fn set_heartbeat_timeout(timeout: Duration) {
    let _ = HEARTBEAT.set(timeout);
}

/// The heartbeat timeout of every activity, the same for the whole life of the process.
pub fn heartbeat_timeout() -> Duration {
    HEARTBEAT.get().copied().unwrap_or(HEARTBEAT_TIMEOUT)
}
