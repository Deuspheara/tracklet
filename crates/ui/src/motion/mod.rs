//! Motion tokens and the motion helper layer. Nothing is longer than `SLOW`.
//!
//! Owns: duration tokens, reduced-motion detection, row flash registry. Submodules: `ease` (pure
//! easing / delay / offset math, unit-tested), `tween` (value tween element: toggle knob, progress,
//! check draw, chart series), `anim` (element helpers `fade_in`, `slide_fade_in`,
//! `fade_out`, `pressed_scale`), `tooltip_clock` (first-delay / instant-swap logic).
//!
//! Which helper for what: content that changed (route, tab, count) -> `swap`; a glyph that changed
//! (status, priority) -> `pop`; a section or rail opening and closing -> `collapse` /
//! `collapse_x`; items layout moved -> `glide`; the active tab or segment -> `slide_thumb` +
//! `slide_target`. `swap`, `pop` and `glide` need `begin_frame` once per window frame.
//! Not allowed: screen specific motion.
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

mod anim;
mod collapse;
mod ease;
mod glide;
mod pop;
mod slide_thumb;
mod slots;
mod swap;
mod tooltip_clock;
mod tween;

pub use anim::*;
pub use collapse::*;
pub use ease::*;
pub use glide::*;
pub use pop::*;
pub use slide_thumb::*;
pub use slots::{Slots, begin_frame, key_of};
pub use swap::*;
pub use tooltip_clock::*;
pub use tween::{Tween, TweenCore, canvas_tween, canvas_tween_series, series_at, tween};

/// Keyboard-driven selection: no animation.
pub const INSTANT: Duration = Duration::ZERO;
/// One frame at 60 Hz: the pause long jobs on the UI thread leave between their batches.
pub const FRAME: Duration = Duration::from_millis(16);
/// Hover backgrounds, icon colour.
pub const FAST: Duration = Duration::from_millis(90);
/// Popovers, menus, tooltips.
pub const BASE: Duration = Duration::from_millis(160);
/// Modals, panels, sidebar collapse.
pub const SLOW: Duration = Duration::from_millis(200);
/// Exits are shorter than enters.
pub const EXIT_FAST: Duration = Duration::from_millis(80);
/// Base duration of exit animations.
pub const EXIT_BASE: Duration = Duration::from_millis(120);
/// Tooltip delay before the first tooltip shows (later ones are instant).
pub const TOOLTIP_DELAY: Duration = Duration::from_millis(450);
/// After a tooltip hides, another target within this window shows its tooltip with no delay.
pub const TOOLTIP_COOLDOWN: Duration = Duration::from_millis(300);
/// Travel of popover / menu / tooltip enters (interactions.md 1.4).
pub const SLIDE_PX: f32 = 4.;
/// Travel of modal panel enters (interactions.md 1.5).
pub const MODAL_SLIDE_PX: f32 = 6.;
/// After an `Esc` inside a focus trap, how long to wait for a re-render of the trap before
/// deciding it was closed (and focus goes back to the invoker).
pub const CLOSE_GRACE: Duration = Duration::from_millis(80);
/// How long an action started from a list waits for what it just asked the server for (an issue's
/// comments) before going on with what is there.
pub const LOAD_WAIT: Duration = Duration::from_millis(500);
/// How long a pointer rests on a menu row it was crossing to reach a submenu before the row
/// counts (`ui::heading_to`).
pub const AIM_REST: Duration = Duration::from_millis(300);
/// Half a cycle of the text caret: lit, then dark.
pub const CARET_BLINK: Duration = Duration::from_millis(530);
/// How long a scrollbar stays after the content stops moving.
pub const SCROLLBAR_IDLE: Duration = Duration::from_millis(900);
/// One shimmer cycle of skeleton placeholders.
pub const SHIMMER: Duration = Duration::from_millis(1200);
/// One turn of the spinner.
pub const SPIN: Duration = Duration::from_millis(900);
/// How long a toast stays before it is removed (it fades during the last `EXIT_BASE`).
pub const TOAST_TTL: Duration = Duration::from_secs(5);

thread_local! {
    static FORCED_REDUCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Reduce motion on this thread whatever the system says: layout tests judge settled frames.
pub fn force_reduce_motion() {
    FORCED_REDUCE.set(true);
}

/// True when overlays must appear at their final state (interactions.md 1.9): `TRACKLET_REDUCE_MOTION`
/// (any value but `0`), the macOS "Reduce motion" accessibility setting as last read
/// ([`follow_system`]), or a plain `--capture` (frames are not pumped there, so animations would
/// freeze mid-way). Interaction captures (`--state hover:...` etc.) and `--record` pump frames
/// themselves and keep the real motion.
pub fn reduce_motion() -> bool {
    if FORCED_REDUCE.get() {
        return true;
    }
    match REDUCE.load(Ordering::Relaxed) {
        UNREAD => read_reduce_motion(),
        v => v == REDUCED,
    }
}

/// The one switch: read the setting again and give GPUI (its animations, and the foundation's)
/// the same answer as our helpers. Call at start and whenever the app comes back to the front,
/// where the user may just have changed it.
pub fn follow_system(cx: &mut gpui::App) {
    read_reduce_motion();
    cx.set_reduce_motion(reduce_motion());
}

const UNREAD: u8 = 0;
const MOVING: u8 = 1;
const REDUCED: u8 = 2;
static REDUCE: AtomicU8 = AtomicU8::new(UNREAD);

fn read_reduce_motion() -> bool {
    let env = std::env::var_os("TRACKLET_REDUCE_MOTION").map(|v| v != "0");
    let args: Vec<String> = std::env::args().collect();
    let reduced = decide(env, &args, system_reduce_motion);
    let v = if reduced { REDUCED } else { MOVING };
    REDUCE.store(v, Ordering::Relaxed);
    reduced
}

/// The environment wins, then what a capture needs, then the system.
fn decide(env: Option<bool>, args: &[String], system: impl FnOnce() -> bool) -> bool {
    if let Some(v) = env {
        return v;
    }
    if !args.iter().any(|a| a == "--record") && args.iter().any(|a| a == "--capture") {
        let interaction = args
            .iter()
            .position(|a| a == "--state")
            .and_then(|i| args.get(i + 1))
            .is_some_and(|s| is_interaction_state(s));
        return !interaction;
    }
    system()
}

/// `--state` values driven by the interaction harness (they pump frames until motion settles).
pub fn is_interaction_state(s: &str) -> bool {
    ["hover:", "pressed:", "focus:", "menu-open", "dragging"]
        .iter()
        .any(|p| s.starts_with(p))
}

/// NSWorkspace `accessibilityDisplayShouldReduceMotion`.
#[cfg(target_os = "macos")]
fn system_reduce_motion() -> bool {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    unsafe {
        let Some(cls) = AnyClass::get(c"NSWorkspace") else {
            return false;
        };
        let ws: *mut AnyObject = msg_send![cls, sharedWorkspace];
        if ws.is_null() {
            return false;
        }
        msg_send![ws, accessibilityDisplayShouldReduceMotion]
    }
}
/// The browser's `prefers-reduced-motion`.
#[cfg(target_family = "wasm")]
fn system_reduce_motion() -> bool {
    web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|q| q.matches())
}
#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
fn system_reduce_motion() -> bool {
    false
}

/// Progress 0..1 of an enter transition of `dur` started at `since` (ease-out quint), or 1 when
/// motion is reduced. For hand-rolled transitions that cannot use `with_animation`.
pub fn progress(since: web_time::Instant, dur: Duration) -> f32 {
    if reduce_motion() || dur.is_zero() {
        return 1.;
    }
    ease_enter(norm(since.elapsed(), dur))
}

/// Pressed fill (interactions.md 1.8): one step (4% lightness) away from `c` in the direction of
/// the surface contrast (darker on light themes, lighter on dark ones).
pub fn pressed(c: gpui::Hsla, light: bool) -> gpui::Hsla {
    let d = if light { -0.04 } else { 0.04 };
    gpui::Hsla {
        l: (c.l + d).clamp(0., 1.),
        ..c
    }
}

/// How long the "find the row that just moved" highlight takes to fade (interactions.md 1.7).
pub const FLASH: Duration = Duration::from_millis(1200);

static FLASHES: std::sync::Mutex<Vec<(u128, web_time::Instant)>> =
    std::sync::Mutex::new(Vec::new());

/// Mark rows (by issue id) whose group/value just changed; they highlight and fade out.
pub fn flash(ids: impl IntoIterator<Item = u128>) {
    let mut f = FLASHES.lock().unwrap();
    let now = web_time::Instant::now();
    f.retain(|(_, t)| now.duration_since(*t) < FLASH);
    for id in ids {
        f.retain(|(i, _)| *i != id);
        f.push((id, now));
    }
}

/// Start time of a still-running flash for `id`, as ms since an arbitrary epoch, usable as part
/// of an animation id so every new flash restarts the fade.
pub fn flash_start(id: u128) -> Option<u64> {
    let f = FLASHES.lock().unwrap();
    let (_, t) = f.iter().find(|(i, _)| *i == id)?;
    if t.elapsed() >= FLASH {
        return None;
    }
    static EPOCH: std::sync::OnceLock<web_time::Instant> = std::sync::OnceLock::new();
    let e = *EPOCH.get_or_init(web_time::Instant::now);
    Some(t.saturating_duration_since(e).as_millis() as u64)
}

/// Debounce before a text edit is flushed to the sync layer (not an animation).
pub const TEXT_FLUSH_DEBOUNCE: Duration = Duration::from_millis(150);

/// Extra time added when scheduling the removal of an exiting overlay (covers one frame).
pub const EXIT_SLACK: Duration = Duration::from_millis(20);

#[cfg(test)]
mod reduce_tests {
    use super::decide;

    fn args(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn the_environment_then_the_capture_then_the_system_decides() {
        let app = args("tracklet");
        assert!(decide(None, &app, || true));
        assert!(!decide(None, &app, || false));
        assert!(!decide(Some(false), &app, || true));
        assert!(decide(Some(true), &args("tracklet --record x"), || false));
        assert!(decide(None, &args("tracklet --capture x.png"), || false));
        let hover = args("tracklet --capture x.png --state hover:tab-2");
        assert!(!decide(None, &hover, || true));
        let record = args("tracklet --capture x.png --record y.mp4");
        assert!(!decide(None, &record, || false));
    }
}
