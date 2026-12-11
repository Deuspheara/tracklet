//! Where Temporal runs background workflows (`TEMPORAL_*`).
//!
//! Owns: `TemporalConfig` and its reading. Must not: talk to Temporal (see `integrations`).

/// Where Temporal is.
#[derive(Clone, Debug)]
pub struct TemporalConfig {
    pub address: String,
    pub namespace: String,
    /// `TEMPORAL_TASK_QUEUE`: the queue server and worker meet on (tests use their own).
    pub task_queue: String,
}

impl TemporalConfig {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> Option<TemporalConfig> {
        var("TEMPORAL_ADDRESS").map(|address| TemporalConfig {
            address,
            namespace: var("TEMPORAL_NAMESPACE").unwrap_or_else(|| "tracklet".into()),
            task_queue: var("TEMPORAL_TASK_QUEUE")
                .unwrap_or_else(|| crate::integrations::contract::TASK_QUEUE.into()),
        })
    }
}
