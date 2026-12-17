//! BatchLoader (coalesces lazy loads into one request per frame) and the predictive prefetcher.
//! Lookup order is memory → SQLite (`loaded_keys`) → network; this type owns the first and last step.
use model::*;
use protocol::{BatchKey, BatchRequest};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Default)]
pub struct BatchLoader {
    /// Keys already fetched (mirrors the `loaded_keys` table).
    loaded: HashSet<(ModelKind, String, Uuid)>,
    queued: Vec<BatchKey>,
    /// Queued or on the way: not to be asked for again.
    pending: HashSet<(ModelKind, String, Uuid)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Want {
    AlreadyLoaded,
    Queued,
}

impl BatchLoader {
    pub fn mark_loaded(&mut self, model: ModelKind, field: &str, value: Uuid) {
        self.loaded.insert((model, field.to_string(), value));
    }
    pub fn is_loaded(&self, model: ModelKind, field: &str, value: Uuid) -> bool {
        self.loaded.contains(&(model, field.to_string(), value))
    }
    pub fn loaded_keys(&self) -> impl Iterator<Item = &(ModelKind, String, Uuid)> {
        self.loaded.iter()
    }

    pub fn want(&mut self, model: ModelKind, field: &str, value: Uuid) -> Want {
        let k = (model, field.to_string(), value);
        if self.loaded.contains(&k) || !self.pending.insert(k) {
            return Want::AlreadyLoaded;
        }
        self.queued.push(BatchKey {
            model,
            index_key: field.to_string(),
            value,
        });
        Want::Queued
    }

    /// Called once per frame: drains queued keys into a single request (<= 500 keys).
    pub fn take_batch(&mut self) -> Option<BatchRequest> {
        if self.queued.is_empty() {
            return None;
        }
        let n = self.queued.len().min(500);
        let keys: Vec<BatchKey> = self.queued.drain(..n).collect();
        Some(BatchRequest { keys })
    }

    pub fn on_response(&mut self, req: &BatchRequest) {
        for k in &req.keys {
            let key = (k.model, k.index_key.clone(), k.value);
            self.pending.remove(&key);
            self.loaded.insert(key);
        }
    }
    /// Request failed: allow retry.
    pub fn on_failure(&mut self, req: &BatchRequest) {
        for k in &req.keys {
            self.pending
                .remove(&(k.model, k.index_key.clone(), k.value));
        }
    }
    pub fn forget_all(&mut self) {
        self.loaded.clear();
        self.queued.clear();
        self.pending.clear();
    }
}

/// When an issue gains focus, warm its comments, history, reactions and GitHub links plus those
/// of the next `ahead` issues.
pub fn prefetch_issue_focus(
    loader: &mut BatchLoader,
    ordered_issue_ids: &[Uuid],
    focused: usize,
    ahead: usize,
) {
    for id in ordered_issue_ids.iter().skip(focused).take(ahead + 1) {
        loader.want(ModelKind::Comment, "issue_id", *id);
        loader.want(ModelKind::IssueHistory, "issue_id", *id);
        loader.want(ModelKind::Reaction, "issue_id", *id);
        loader.want(ModelKind::GitLink, "issue_id", *id);
        loader.want(ModelKind::ExternalLink, "issue_id", *id);
        loader.want(ModelKind::IssueWorkspace, "issue_id", *id);
        loader.want(ModelKind::IssueCheckpoint, "issue_id", *id);
        loader.want(ModelKind::IssueDescriptionVersion, "issue_id", *id);
    }
}
