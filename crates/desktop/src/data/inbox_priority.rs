//! What the inbox's Priority tab holds.
//! Owns: `PriorityRule`, `InboxTab`.
//! Not allowed: rendering or mutation.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The tab of the inbox: everything, what needs attention, or the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum InboxTab {
    #[default]
    All,
    Priority,
    Other,
}

impl InboxTab {
    pub const ALL: [InboxTab; 3] = [InboxTab::All, InboxTab::Priority, InboxTab::Other];
    pub fn label(self) -> &'static str {
        match self {
            InboxTab::All => "All",
            InboxTab::Priority => "Priority",
            InboxTab::Other => "Other",
        }
    }
}

/// Which notifications need attention, as this person chose.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct PriorityRule {
    /// Notification kinds (`Notification.kind`).
    pub kinds: BTreeSet<i64>,
    /// Whether those kinds count when an agent is behind them.
    pub agents: bool,
    /// Anything about an urgent issue.
    pub urgent: bool,
}

impl Default for PriorityRule {
    fn default() -> Self {
        // Assignments, mentions and reminders.
        PriorityRule {
            kinds: BTreeSet::from([0, 1, model::NOTIFICATION_REMINDER]),
            agents: true,
            urgent: true,
        }
    }
}

impl PriorityRule {
    pub fn holds(&self, kind: i64, from_agent: bool, urgent_issue: bool) -> bool {
        // A reminder is one's own, whoever the agents setting is about.
        let own = kind == model::NOTIFICATION_REMINDER;
        let by_kind = self.kinds.contains(&kind) && (own || self.agents || !from_agent);
        by_kind || (self.urgent && urgent_issue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_sources_and_urgency_decide() {
        let mut r = PriorityRule::default();
        assert!(r.holds(1, false, false) && !r.holds(3, false, false));
        assert!(r.holds(3, false, true), "urgent");
        r.agents = false;
        r.urgent = false;
        assert!(!r.holds(1, true, true));
        assert!(r.holds(model::NOTIFICATION_REMINDER, true, false));
    }
}
