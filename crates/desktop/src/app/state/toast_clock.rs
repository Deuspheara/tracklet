//! Toast ages, which stand still while the pointer is on a toast, and which toasts have been
//! said aloud.
//!
//! Owns: `ToastClock`. Not allowed: the toasts themselves (`Tracklet::toasts`).
use std::time::Duration;
use ui::motion::{EXIT_BASE, TOAST_TTL};
use web_time::Instant;

/// See the module docs. A toast is known by the instant it was pushed.
#[derive(Default)]
pub struct ToastClock {
    held: Option<Instant>,
    /// Per toast: how long its age has stood still, and its age when it last moved on.
    waited: Vec<(Instant, Duration, Duration)>,
    said: Option<Instant>,
}

/// The age from which a toast fades: a held toast stops before it.
fn full() -> Duration {
    TOAST_TTL.saturating_sub(EXIT_BASE)
}

impl ToastClock {
    fn entry(&self, at: Instant) -> (Duration, Duration) {
        self.waited
            .iter()
            .find(|w| w.0 == at)
            .map_or_else(Default::default, |w| (w.1, w.2))
    }

    /// How old the toast pushed at `at` is, at `now`.
    pub fn age_at(&self, at: Instant, now: Instant) -> Duration {
        let age = self
            .held
            .unwrap_or(now)
            .saturating_duration_since(at)
            .saturating_sub(self.entry(at).0);
        match self.held {
            Some(_) => age.min(full()),
            None => age,
        }
    }

    pub fn age(&self, at: Instant) -> Duration {
        self.age_at(at, Instant::now())
    }

    /// The age at which the toast last started moving again (zero if it never stopped).
    pub fn since(&self, at: Instant) -> Duration {
        self.entry(at).1
    }

    /// The pointer came onto a toast.
    pub fn hold_at(&mut self, now: Instant) {
        self.held.get_or_insert(now);
    }

    /// The pointer left: the `live` toasts age again from where they stood.
    pub fn release_at(&mut self, live: impl IntoIterator<Item = Instant>, now: Instant) {
        let Some(held) = self.held else { return };
        let waited = live
            .into_iter()
            .map(|at| {
                let (before, _) = self.entry(at);
                let age = held.saturating_duration_since(at).saturating_sub(before);
                // One caught fading goes back to just before it.
                let back = age.saturating_sub(full());
                let paused = before + now.saturating_duration_since(held.max(at)) + back;
                (at, paused, age - back)
            })
            .collect();
        self.waited = waited;
        self.held = None;
    }

    /// Whether the toast pushed at `at` is new here: true once.
    pub fn first_time(&mut self, at: Instant) -> bool {
        let new = self.said.is_none_or(|said| at > said);
        if new {
            self.said = Some(at);
        }
        new
    }

    /// No toast is left.
    pub fn clear(&mut self) {
        self.held = None;
        self.waited.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn a_held_toast_stands_still_then_goes_on() {
        let t = Instant::now();
        let mut clock = ToastClock::default();
        assert_eq!(clock.age_at(t, t + S), S);
        clock.hold_at(t + S);
        assert_eq!(clock.age_at(t, t + 20 * S), S);
        clock.release_at([t], t + 20 * S);
        assert_eq!(clock.since(t), S);
        assert_eq!(clock.age_at(t, t + 21 * S), 2 * S);
        // Held again: the waits add up.
        clock.hold_at(t + 21 * S);
        clock.release_at([t], t + 30 * S);
        assert_eq!(clock.age_at(t, t + 31 * S), 3 * S);
    }

    #[test]
    fn a_toast_caught_while_fading_comes_back_whole() {
        let t = Instant::now();
        let mut clock = ToastClock::default();
        let late = t + TOAST_TTL - EXIT_BASE / 2;
        clock.hold_at(late);
        assert_eq!(clock.age_at(t, late + S), full());
        clock.release_at([t], late + S);
        assert_eq!(clock.age_at(t, late + S), full());
    }

    #[test]
    fn each_toast_is_said_once() {
        let t = Instant::now();
        let mut clock = ToastClock::default();
        assert!(clock.first_time(t));
        assert!(!clock.first_time(t));
        assert!(clock.first_time(t + S));
        assert!(!clock.first_time(t));
    }
}
