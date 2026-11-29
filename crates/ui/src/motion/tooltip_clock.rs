//! Tooltip timing: first tooltip waits `TOOLTIP_DELAY`; while one is visible, or within
//! `TOOLTIP_COOLDOWN` of the last one hiding, the next shows with no delay and no fade.
//!
//! Owns: `TooltipClock` (pure, testable), the process wide `tooltip_delay` / `tooltip_shown` /
//! `tooltip_hidden` used by `ui::tooltip`.
use super::{TOOLTIP_COOLDOWN, TOOLTIP_DELAY};
use std::sync::Mutex;
use std::time::Duration;
use web_time::Instant;

/// Visible-count and last-hide time of the tooltip group.
#[derive(Default, Debug)]
pub struct TooltipClock {
    visible: usize,
    last_hidden: Option<Instant>,
}

impl TooltipClock {
    /// A tooltip appeared.
    pub fn shown(&mut self) {
        self.visible += 1;
    }

    /// A tooltip disappeared at `now`.
    pub fn hidden(&mut self, now: Instant) {
        self.visible = self.visible.saturating_sub(1);
        self.last_hidden = Some(now);
    }

    /// True while another tooltip is on screen or one hid within the cooldown.
    pub fn warm(&self, now: Instant) -> bool {
        self.visible > 0
            || self
                .last_hidden
                .is_some_and(|t| now.saturating_duration_since(t) < TOOLTIP_COOLDOWN)
    }

    /// Delay before the next tooltip shows.
    pub fn delay(&self, now: Instant) -> Duration {
        if self.warm(now) {
            Duration::ZERO
        } else {
            TOOLTIP_DELAY
        }
    }
}

static CLOCK: Mutex<TooltipClock> = Mutex::new(TooltipClock {
    visible: 0,
    last_hidden: None,
});

/// Delay for a tooltip that would start now.
pub fn tooltip_delay() -> Duration {
    CLOCK.lock().unwrap().delay(Instant::now())
}

/// True when the next tooltip should swap in without fading.
pub fn tooltip_warm() -> bool {
    CLOCK.lock().unwrap().warm(Instant::now())
}

/// Record a shown tooltip.
pub fn tooltip_shown() {
    CLOCK.lock().unwrap().shown();
}

/// Record a hidden tooltip.
pub fn tooltip_hidden() {
    CLOCK.lock().unwrap().hidden(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_tooltip_waits_the_full_delay() {
        let c = TooltipClock::default();
        assert_eq!(c.delay(Instant::now()), TOOLTIP_DELAY);
    }

    #[test]
    fn instant_while_another_is_visible() {
        let mut c = TooltipClock::default();
        c.shown();
        assert_eq!(c.delay(Instant::now()), Duration::ZERO);
    }

    #[test]
    fn instant_within_cooldown_then_slow_again() {
        let mut c = TooltipClock::default();
        let t0 = Instant::now();
        c.shown();
        c.hidden(t0);
        assert_eq!(c.delay(t0 + Duration::from_millis(299)), Duration::ZERO);
        assert_eq!(c.delay(t0 + Duration::from_millis(300)), TOOLTIP_DELAY);
    }

    #[test]
    fn swap_keeps_group_warm() {
        let mut c = TooltipClock::default();
        let t0 = Instant::now();
        c.shown();
        c.shown();
        c.hidden(t0);
        assert!(c.warm(t0 + Duration::from_secs(5)));
    }
}
