//! How often a connection is reconciled, from how well its webhooks work and how busy it is, or
//! steadily when it has no webhooks (`polled`).
//!
//! Owns: `SyncTimes`, `Facts`, `Health`.
//! Not allowed: IO, the clock, or randomness: all of it is given.
use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// The waits and windows of the schedule.
#[derive(Clone, Copy, Debug)]
pub struct SyncTimes {
    /// Failing, or degraded.
    pub troubled: Duration,
    pub healthy_busy: Duration,
    pub healthy_quiet: Duration,
    pub unproven_busy: Duration,
    pub unproven_quiet: Duration,
    /// A connection that has no webhooks: reading is the only way to see changes.
    pub polled: Duration,
    /// Every connection is reconciled at least this often.
    pub floor: Duration,
    /// A change this recent makes a connection busy.
    pub busy_for: Duration,
    /// A signed delivery this recent proves the webhooks work.
    pub proven_for: Duration,
    /// A problem keeps a connection troubled this long.
    pub troubled_for: Duration,
    /// A change older than this that no delivery announced means a delivery was lost.
    pub late_after: Duration,
}

impl Default for SyncTimes {
    fn default() -> Self {
        let secs = Duration::from_secs;
        SyncTimes {
            troubled: secs(15 * MINUTE),
            healthy_busy: secs(2 * HOUR),
            healthy_quiet: secs(12 * HOUR),
            unproven_busy: secs(15 * MINUTE),
            unproven_quiet: secs(4 * HOUR),
            polled: secs(15 * MINUTE),
            floor: secs(12 * HOUR),
            busy_for: secs(DAY),
            proven_for: secs(7 * DAY),
            troubled_for: secs(DAY),
            late_after: secs(5 * MINUTE),
        }
    }
}

impl SyncTimes {
    /// The usual times with a longest wait of `seconds`, if given (at least five).
    pub fn with_floor(seconds: Option<u64>) -> Self {
        let mut times = SyncTimes::default();
        if let Some(seconds) = seconds {
            times.floor = Duration::from_secs(seconds.max(5));
        }
        times
    }
}

/// What is known of a connection, with times in ms since the epoch.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    pub now: i64,
    pub signed: Option<i64>,
    pub unannounced: Option<i64>,
    pub degraded: Option<i64>,
    pub changed: Option<i64>,
    /// The connection has no webhooks (`SyncSource::polled`).
    pub polled: bool,
}

/// How far the webhooks of a connection can be relied on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    /// A signed delivery lately, and nothing found that one should have announced.
    Healthy,
    /// No sign either way: none arrived lately, perhaps because nothing happened.
    Unproven,
    /// A delivery was lost lately, or runs keep failing.
    Failing,
}

impl Facts {
    fn within(&self, at: Option<i64>, window: Duration) -> bool {
        at.is_some_and(|at| self.now.saturating_sub(at) < window.as_millis() as i64)
    }

    pub fn health(&self, times: &SyncTimes) -> Health {
        if self.within(self.unannounced, times.troubled_for)
            || self.within(self.degraded, times.troubled_for)
        {
            Health::Failing
        } else if self.within(self.signed, times.proven_for) {
            Health::Healthy
        } else {
            Health::Unproven
        }
    }

    /// The wait until the next reconciliation: the first rule that matches, never past the floor.
    pub fn interval(&self, times: &SyncTimes) -> Duration {
        let busy = self.within(self.changed, times.busy_for);
        let wait = match (self.health(times), busy) {
            _ if self.polled => times.polled.min(times.troubled),
            (Health::Failing, _) => times.troubled,
            (Health::Healthy, true) => times.healthy_busy,
            (Health::Healthy, false) => times.healthy_quiet,
            (Health::Unproven, true) => times.unproven_busy,
            (Health::Unproven, false) => times.unproven_quiet,
        };
        wait.min(times.floor)
    }

    /// `interval`, spread by up to a tenth either way (`chance`: 0 to 1) so that connections do
    /// not all wake together, and still never past the floor.
    pub fn jittered(&self, times: &SyncTimes, chance: f64) -> Duration {
        let spread = 0.9 + 0.2 * chance.clamp(0.0, 1.0);
        self.interval(times).mul_f64(spread).min(times.floor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_rule_that_matches_decides() {
        let times = SyncTimes::default();
        let now = 100 * 86_400_000_i64;
        let ago = |seconds: u64| Some(now - seconds as i64 * 1000);
        let facts = Facts {
            now,
            ..Facts::default()
        };
        let hours = |f: Facts| (f.health(&times), f.interval(&times).as_secs() / 60);
        // Nothing known.
        assert_eq!(hours(facts), (Health::Unproven, 240));
        let busy = Facts {
            changed: ago(HOUR),
            ..facts
        };
        assert_eq!(hours(busy), (Health::Unproven, 15));
        let proven = Facts {
            signed: ago(6 * DAY),
            ..facts
        };
        assert_eq!(hours(proven), (Health::Healthy, 720));
        let proven_busy = Facts {
            signed: ago(HOUR),
            changed: ago(23 * HOUR),
            ..facts
        };
        assert_eq!(hours(proven_busy), (Health::Healthy, 120));
        // A week of silence proves nothing any more.
        let silent = Facts {
            signed: ago(8 * DAY),
            ..facts
        };
        assert_eq!(hours(silent), (Health::Unproven, 240));
        // A lost delivery, or failing runs, for a day.
        let lost = Facts {
            unannounced: ago(HOUR),
            ..proven
        };
        assert_eq!(hours(lost), (Health::Failing, 15));
        let degraded = Facts {
            degraded: ago(23 * HOUR),
            ..proven
        };
        assert_eq!(hours(degraded), (Health::Failing, 15));
        let healed = Facts {
            degraded: ago(25 * HOUR),
            unannounced: ago(2 * DAY),
            ..proven
        };
        assert_eq!(hours(healed), (Health::Healthy, 720));
        // No webhooks: read steadily, busy or not.
        let polled = Facts {
            polled: true,
            ..facts
        };
        assert_eq!(hours(polled), (Health::Unproven, 15));
    }

    #[test]
    fn the_floor_holds_whatever_the_state_and_the_spread() {
        let times = SyncTimes::with_floor(Some(3600));
        let facts = Facts {
            now: 1_000_000,
            ..Facts::default()
        };
        assert_eq!(facts.interval(&times), Duration::from_secs(3600));
        assert_eq!(facts.jittered(&times, 1.0), Duration::from_secs(3600));
        assert_eq!(facts.jittered(&times, 0.0), Duration::from_secs(3240));
        assert_eq!(SyncTimes::with_floor(Some(1)).floor, Duration::from_secs(5));
        let usual = SyncTimes::default();
        let quiet = Facts {
            signed: Some(1_000_000),
            ..facts
        };
        assert_eq!(quiet.jittered(&usual, 0.5), usual.healthy_quiet);
        assert!(quiet.jittered(&usual, 1.0) <= usual.floor);
    }
}
