//! Glue between `Tracklet` screens and `ui::anchored_popover`: dismiss closures and trigger lookup.
//!
//! Owns: `dismiss_with`, `trigger`, `exit_dur`, `leaving`.
//! Entry points: `dismiss_with` (click outside / Esc handler that mutates `Tracklet`), `trigger`
//! (last-frame bounds of a `ui::trigger_bounds` key; asks for one more frame when it is missing).
//! Depends on: `ui::anchored_popover`, `shared::presence`.
//! Not allowed: positioning logic (that lives in the primitive).
use super::*;
use gpui::{App, Bounds, Pixels};

/// A dismiss handler running `f` on the `Tracklet` (click outside or Esc of an `anchored_popover`).
pub(crate) fn dismiss_with(
    cx: &mut Context<Tracklet>,
    f: impl Fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let this = cx.entity();
    move |window, app| {
        this.update(app, |t, cx| f(t, window, cx));
    }
}

/// Bounds of the trigger recorded under `key` last frame. A popover opened before its trigger
/// painted (capture states, first frame) schedules another frame and renders nothing meanwhile.
pub(crate) fn trigger(cx: &mut Context<Tracklet>, key: &str) -> Option<Bounds<Pixels>> {
    let b = ui::bounds_of(cx, key);
    if b.is_none() {
        cx.notify();
    }
    b
}

/// Exit duration while a presence ghost renders (`Some` only then): pass to `.exit(..)`.
pub(crate) fn exit_dur() -> Option<std::time::Duration> {
    super::presence::exit_duration()
}

/// A menu drawn by `render` while its state is not the default one, then once more while it
/// fades out after closing. Call it on every frame, open or not.
pub(crate) fn leaving<S: Clone + Default + PartialEq + 'static>(
    this: &mut Tracklet,
    cx: &mut Context<Tracklet>,
    key: &'static str,
    get: fn(&Tracklet) -> S,
    set: fn(&mut Tracklet, S),
    render: impl FnOnce(&mut Tracklet, &mut Context<Tracklet>) -> Option<AnyElement>,
) -> Option<AnyElement> {
    let now = get(this);
    let open = now != S::default();
    super::presence::remember(key, open.then_some(&now));
    if open {
        return render(this, cx);
    }
    this.render_ghost(
        key,
        ui::motion::EXIT_FAST,
        cx,
        set,
        |this| {
            let state = get(this);
            set(this, S::default());
            state
        },
        render,
    )
}
