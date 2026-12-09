//! Which notifications need attention: the inbox's Priority tab.
//! Owns: `PriorityRule`, `NOTIFICATION_REMINDER`.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// `Notification.kind` of a reminder the recipient asked for.
pub const NOTIFICATION_REMINDER: i64 = 4;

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
            kinds: BTreeSet::from([0, 1, NOTIFICATION_REMINDER]),
            agents: true,
            urgent: true,
        }
    }
}

impl PriorityRule {
    pub fn holds(&self, kind: i64, from_agent: bool, urgent_issue: bool) -> bool {
        // A reminder is one's own, whoever the agents setting is about.
        let own = kind == NOTIFICATION_REMINDER;
        let by_kind = self.kinds.contains(&kind) && (own || self.agents || !from_agent);
        by_kind || (self.urgent && urgent_issue)
    }
}
