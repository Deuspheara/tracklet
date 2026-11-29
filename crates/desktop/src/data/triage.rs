//! A team's triage queue as the app reads it (rules and waiting issues are in `Lookup`).
//! Owns: `TriageRule`, `Lookup::{triage_on, waiting, in_queue}`. Entry points: the list query,
//! the triage page, the sidebar count and the "Triage" filter.
//! Not allowed: mutation (`app/actions/triage.rs`).
use super::lookup::Lookup;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TriageRule {
    pub enabled: bool,
    pub require_priority: bool,
}

impl Lookup {
    pub fn triage_on(&self, team: Uuid) -> bool {
        self.triage_rules.get(&team).is_some_and(|r| r.enabled)
    }

    /// Whether `issue` waits in a queue, snoozed or not. A queue switched off holds nothing.
    pub fn waiting(&self, issue: Uuid) -> bool {
        self.triage
            .get(&issue)
            .is_some_and(|(team, _)| self.triage_on(*team))
    }

    /// Whether the triage page of `team` lists `issue` at `now`.
    pub fn in_queue(&self, team: Uuid, issue: Uuid, now: i64, snoozed_too: bool) -> bool {
        self.triage_on(team)
            && self.triage.get(&issue).is_some_and(|(of, until)| {
                *of == team && (snoozed_too || until.is_none_or(|u| u <= now))
            })
    }
}
