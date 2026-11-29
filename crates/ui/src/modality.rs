//! Input modality (keyboard vs pointer), shared by every component and screen.
//!
//! Any key press (modifiers alone excluded: gpui only reports real key downs) switches to
//! `Keyboard`; a pointer move of at least 2px switches back to `Pointer` (scrolling content under
//! a still cursor sends no moves, so it never counts). Hover fills and tooltips are suppressed in
//! `Keyboard` mode; the focus ring shows only for keyboard focus.
//!
//! Owns: `InputModality`, `Tracker` (pure), process-wide `current`, `is_keyboard`, `note_key`,
//! `note_pointer`, `install`. Screens may keep their own flags; they can read `is_keyboard()`.
use std::sync::Mutex;

/// Minimum pointer travel (px, either axis) that counts as a real move.
pub const MOVE_THRESHOLD: f32 = 2.;

/// Last kind of input the user used.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum InputModality {
    Keyboard,
    #[default]
    Pointer,
}

/// Modality state machine.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tracker {
    mode: InputModality,
    last: (f32, f32),
}

impl Tracker {
    /// A key was pressed. Returns true when the modality changed.
    pub fn key(&mut self) -> bool {
        let changed = self.mode != InputModality::Keyboard;
        self.mode = InputModality::Keyboard;
        changed
    }

    /// Pointer at `(x, y)`. Returns true when the modality changed.
    pub fn pointer(&mut self, x: f32, y: f32) -> bool {
        let moved = (x - self.last.0).abs().max((y - self.last.1).abs()) >= MOVE_THRESHOLD;
        if !moved {
            return false;
        }
        self.last = (x, y);
        let changed = self.mode != InputModality::Pointer;
        self.mode = InputModality::Pointer;
        changed
    }

    /// Current mode.
    pub fn mode(&self) -> InputModality {
        self.mode
    }
}

static TRACKER: Mutex<Tracker> = Mutex::new(Tracker {
    mode: InputModality::Pointer,
    last: (0., 0.),
});

/// Current modality.
pub fn current() -> InputModality {
    TRACKER.lock().unwrap().mode()
}

/// True while the keyboard is the active input.
pub fn is_keyboard() -> bool {
    current() == InputModality::Keyboard
}

/// Record a key press.
pub fn note_key() -> bool {
    TRACKER.lock().unwrap().key()
}

/// Record a pointer position (window space). Returns true when this flipped keyboard -> pointer.
pub fn note_pointer(x: f32, y: f32) -> bool {
    TRACKER.lock().unwrap().pointer(x, y)
}

/// Register the application-wide key observer (called by `ui::init`).
pub fn install(cx: &mut gpui::App) {
    cx.observe_keystrokes(|_, window, cx| {
        if note_key() {
            window.refresh();
            let _ = cx;
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_switches_to_keyboard_and_real_move_switches_back() {
        let mut t = Tracker::default();
        assert_eq!(t.mode(), InputModality::Pointer);
        assert!(t.key());
        assert!(!t.key());
        assert_eq!(t.mode(), InputModality::Keyboard);
        assert!(t.pointer(100., 100.));
        assert_eq!(t.mode(), InputModality::Pointer);
    }

    #[test]
    fn sub_threshold_jitter_stays_keyboard() {
        let mut t = Tracker::default();
        t.pointer(100., 100.);
        t.key();
        assert!(!t.pointer(101., 100.5));
        assert_eq!(t.mode(), InputModality::Keyboard);
        assert!(t.pointer(103., 100.));
        assert_eq!(t.mode(), InputModality::Pointer);
    }

    #[test]
    fn jitter_does_not_drift_the_reference_point() {
        let mut t = Tracker::default();
        t.pointer(50., 50.);
        t.key();
        t.pointer(51., 50.);
        t.pointer(52., 50.); // only 2 from the original (50): counts
        assert_eq!(t.mode(), InputModality::Pointer);
    }
}
