//! Change memory: which value each named slot showed last frame, and when it last changed.
//!
//! Owns: `Slots` (pure, unit-tested), `key_of`, `begin_frame`, and the thread-local registry the
//! change driven elements (`swap`, `pop`) read. A slot that was not drawn in the previous frame
//! counts as new, so something that comes back on screen does not replay an old change.
//! Not allowed: gpui elements, durations (callers pass payloads that carry them).
use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use web_time::Instant;

/// Hash of anything that names a slot or a value.
pub fn key_of(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

thread_local! {
    static FRAME: Cell<u64> = const { Cell::new(1) };
}

/// Call once at the start of every window frame (the root view's render).
pub fn begin_frame() {
    FRAME.set(FRAME.get() + 1);
}

/// The current frame number.
pub fn frame() -> u64 {
    FRAME.get()
}

/// Most slots kept before the ones not drawn lately are forgotten.
const CAP: usize = 4096;

#[derive(Clone, Copy)]
struct Slot<P> {
    value: u64,
    changed: Option<(Instant, P)>,
    frame: u64,
}

/// Registry of slots; `P` is what a change carries (how to animate it).
pub struct Slots<P>(HashMap<u64, Slot<P>>);

impl<P> Default for Slots<P> {
    fn default() -> Self {
        Slots(HashMap::new())
    }
}

impl<P: Copy> Slots<P> {
    /// Record that `slot` shows `value` in `frame`. Returns the start (and payload) of its latest
    /// change, or `None` when it has not changed since it appeared. With `on_mount` appearing
    /// counts as a change.
    pub fn observe(
        &mut self,
        slot: u64,
        value: u64,
        frame: u64,
        now: Instant,
        on_mount: bool,
        payload: P,
    ) -> Option<(Instant, P)> {
        if self.0.len() >= CAP {
            self.0.retain(|_, s| s.frame + 1 >= frame);
        }
        let appeared = Slot {
            value,
            changed: on_mount.then_some((now, payload)),
            frame,
        };
        let s = self.0.entry(slot).or_insert(appeared);
        if s.frame + 1 < frame {
            *s = appeared;
        } else if s.value != value {
            s.value = value;
            s.changed = Some((now, payload));
        }
        s.frame = frame;
        s.changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sight_is_not_a_change_but_a_new_value_is() {
        let t = Instant::now();
        let mut s = Slots::<u8>::default();
        assert!(s.observe(1, 10, 1, t, false, 0).is_none());
        assert!(s.observe(1, 10, 2, t, false, 1).is_none());
        assert_eq!(s.observe(1, 11, 3, t, false, 2), Some((t, 2)));
        // The change keeps its payload while the value stays.
        assert_eq!(s.observe(1, 11, 4, t, false, 3), Some((t, 2)));
    }

    #[test]
    fn a_slot_that_left_the_screen_starts_over() {
        let t = Instant::now();
        let mut s = Slots::<u8>::default();
        s.observe(1, 10, 1, t, false, 0);
        assert!(s.observe(1, 11, 5, t, false, 0).is_none());
        assert_eq!(s.observe(1, 11, 9, t, true, 7), Some((t, 7)));
    }

    #[test]
    fn observing_twice_in_one_frame_is_stable() {
        let t = Instant::now();
        let mut s = Slots::<u8>::default();
        s.observe(1, 10, 1, t, false, 0);
        let a = s.observe(1, 11, 2, t, false, 1);
        assert_eq!(s.observe(1, 11, 2, t, false, 9), a);
    }
}
