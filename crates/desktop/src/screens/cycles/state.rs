//! Cycle row data: status and the derived `CRow` summary.
//! Owns: `CycleStatus`, `CRow`.
//! Not allowed: rendering.
use super::*;

/// Where a cycle sits relative to today.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CycleStatus {
    Current,
    Upcoming,
    Past,
}

/// Cycle summary row.
#[derive(Clone)]
pub(crate) struct CRow {
    pub id: Uuid,
    pub team: Uuid,
    pub name: String,
    pub starts: i64,
    pub ends: i64,
    pub done: usize,
    pub started: usize,
    pub total: usize,
    pub status: CycleStatus,
    pub issues: Vec<Uuid>,
}

impl CRow {
    /// Completed fraction in `0.0..=1.0`.
    pub fn frac(&self) -> f32 {
        if self.total == 0 {
            0.
        } else {
            self.done as f32 / self.total as f32
        }
    }
}
