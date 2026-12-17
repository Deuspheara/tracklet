//! Presence: keep an overlay on screen for its exit animation after its state is gone.
//!
//! Owns: the ghost registry (thread local, one slot per overlay key), `Tracklet::render_ghost`
//! and `exit_fade`. Entry points: `remember` (per frame, clonable state), `stash` (at the close
//! site, non clonable state), `reopen`, `Tracklet::render_ghost`, `exit_fade`.
//!
//! Flow: an owner remembers or stashes its state; once the live state is gone the slot is
//! "closed" and `render_ghost` puts the last state back into the owner's fields, renders the
//! overlay once more with `exit_fade` applied (fade_out over the exit token, input shield on top)
//! and removes the state again. After the exit duration the slot is dropped. Reduced motion
//! skips everything. Focus: while a ghost renders, `ui::focus_trap` does not count as "seen",
//! so the Esc focus restore still fires after the grace period.
//! Not allowed: owning overlay state (owners keep it), durations other than `ui::motion` tokens.
use super::*;
use gpui::ParentElement;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;
use web_time::Instant;

/// One overlay's last state and when it closed.
#[derive(Default)]
struct Slot {
    state: Option<Box<dyn Any>>,
    closed_at: Option<Instant>,
    timer: bool,
    /// The last app frame the overlay was drawn open.
    seen: u64,
}

/// Pure registry (time is passed in so the transitions are unit-testable).
#[derive(Default)]
struct Registry(HashMap<&'static str, Slot>, u64);

impl Registry {
    fn remember<S: Clone + 'static>(&mut self, key: &'static str, live: Option<&S>, now: Instant) {
        match live {
            Some(s) => {
                let slot = self.0.entry(key).or_default();
                slot.state = Some(Box::new(s.clone()));
                slot.closed_at = None;
                slot.timer = false;
                slot.seen = self.1;
            }
            None => {
                if let Some(slot) = self.0.get_mut(key)
                    && slot.closed_at.is_none()
                    && slot.state.is_some()
                {
                    // Its owner was off screen since: it closed out of sight, nothing to fade.
                    if slot.seen + 1 < self.1 {
                        self.0.remove(key);
                    } else {
                        slot.closed_at = Some(now);
                    }
                }
            }
        }
    }

    /// The app view goes away (sign-in, another workspace): nothing of it may fade in the next.
    fn forget_all(&mut self) {
        self.0.clear();
    }

    /// A new app frame: an overlay whose owner skips one has left the screen.
    fn next_frame(&mut self) {
        self.1 += 1;
    }

    fn stash<S: 'static>(&mut self, key: &'static str, state: S, now: Instant) {
        self.0.insert(
            key,
            Slot {
                state: Some(Box::new(state)),
                closed_at: Some(now),
                timer: false,
                seen: 0,
            },
        );
    }

    /// The closed state while its exit runs: `(state, remaining, first call)`.
    fn begin<S: 'static>(
        &mut self,
        key: &'static str,
        dur: Duration,
        now: Instant,
    ) -> Option<(S, Duration, bool)> {
        let slot = self.0.get_mut(key)?;
        let at = slot.closed_at?;
        let elapsed = now.saturating_duration_since(at);
        if elapsed >= dur {
            self.0.remove(key);
            return None;
        }
        let first = !std::mem::replace(&mut slot.timer, true);
        let s = *slot.state.take()?.downcast::<S>().ok()?;
        Some((s, dur - elapsed, first))
    }

    fn end<S: 'static>(&mut self, key: &'static str, state: S) {
        if let Some(slot) = self.0.get_mut(key) {
            slot.state = Some(Box::new(state));
        }
    }
}

thread_local! {
    static REG: RefCell<Registry> = RefCell::new(Registry::default());
    static EXIT: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// Drop every slot; for when the app view is off screen or replaced.
pub(crate) fn forget_all() {
    REG.with(|r| r.borrow_mut().forget_all());
}

/// Once at the start of every app frame, before any `remember`.
pub(crate) fn next_frame() {
    REG.with(|r| r.borrow_mut().next_frame());
}

/// Per-frame while the overlay may be open: `Some(live)` remembers it, `None` marks it closed.
pub(crate) fn remember<S: Clone + 'static>(key: &'static str, live: Option<&S>) {
    if ui::motion::reduce_motion() {
        return;
    }
    REG.with(|r| r.borrow_mut().remember(key, live, Instant::now()));
}

/// At the close site: hand over the state that is about to be dropped.
pub(crate) fn stash<S: 'static>(key: &'static str, state: S) {
    if ui::motion::reduce_motion() {
        return;
    }
    REG.with(|r| r.borrow_mut().stash(key, state, Instant::now()));
}

/// The overlay is live again (or was replaced): forget any ghost.
pub(crate) fn reopen(key: &'static str) {
    REG.with(|r| {
        if let Some(s) = r.borrow_mut().0.get_mut(key) {
            s.closed_at = None;
        }
    });
}

/// Exit duration while a ghost renders (`None` otherwise); for `AnchoredPopover::exit`.
pub(crate) fn exit_duration() -> Option<Duration> {
    EXIT.with(Cell::get)
}

/// Fade a ghost overlay out (opacity 1 -> 0 over the exit token) and block input to it with a
/// transparent shield above its content. Outside a ghost render this returns `el` untouched.
/// Apply it to the element *inside* a `deferred(..)` (opacity does not cross deferral).
pub(crate) fn exit_fade<E>(el: E, id: &'static str) -> AnyElement
where
    E: Styled + ParentElement + IntoElement + 'static,
{
    let Some(dur) = EXIT.with(Cell::get) else {
        return el.into_any_element();
    };
    let shield = div().absolute().top_0().left_0().size_full().occlude();
    ui::motion::fade_out(el.child(shield), id, dur)
}

/// State of the modal overlay layer (palette, create issue, picker) kept for its exit.
pub(crate) struct OverlayGhost {
    pub overlay: Overlay,
    pub create: Option<CreateState>,
    pub picker: Option<Picker>,
}

impl Tracklet {
    /// Hand the modal overlay's state to the exit animation (call before clearing it).
    pub(crate) fn stash_overlay_exit(&mut self) {
        if self.overlay != Overlay::None {
            stash(
                "overlay",
                OverlayGhost {
                    overlay: self.overlay,
                    create: self.create.take(),
                    picker: self.picker.take(),
                },
            );
        }
    }

    /// The closed modal overlay (palette / create / picker), fading out.
    pub(crate) fn render_overlay_exit(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.render_ghost(
            "overlay",
            ui::motion::EXIT_BASE,
            cx,
            |this, g: OverlayGhost| {
                this.overlay = g.overlay;
                this.create = g.create;
                this.picker = g.picker;
            },
            |this| OverlayGhost {
                overlay: std::mem::replace(&mut this.overlay, Overlay::None),
                create: this.create.take(),
                picker: this.picker.take(),
            },
            |this, cx| match this.overlay {
                Overlay::Palette => Some(this.render_palette_overlay(cx)),
                Overlay::Create => Some(this.render_create_overlay(cx)),
                Overlay::Picker => Some(this.render_picker_overlay(cx)),
                Overlay::Import => Some(this.render_import_overlay(cx)),
                Overlay::None => None,
            },
        )
    }

    /// Render a closed overlay once more for its exit. `put` moves the ghost state into the owner's
    /// fields, `take` moves it back out after `render`; `dur` is an exit token.
    pub(crate) fn render_ghost<S: 'static>(
        &mut self,
        key: &'static str,
        dur: Duration,
        cx: &mut Context<Self>,
        put: impl FnOnce(&mut Self, S),
        take: impl FnOnce(&mut Self) -> S,
        render: impl FnOnce(&mut Self, &mut Context<Self>) -> Option<AnyElement>,
    ) -> Option<AnyElement> {
        if ui::motion::reduce_motion() {
            return None;
        }
        let (state, remaining, first) =
            REG.with(|r| r.borrow_mut().begin::<S>(key, dur, Instant::now()))?;
        if first {
            // Nothing else re-renders once the fade has ended: drop the ghost then.
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(remaining + ui::motion::EXIT_SLACK)
                    .await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        put(self, state);
        EXIT.with(|e| e.set(Some(dur)));
        ui::set_trap_exiting(true);
        let el = render(self, cx);
        ui::set_trap_exiting(false);
        EXIT.with(|e| e.set(None));
        let state = take(self);
        REG.with(|r| r.borrow_mut().end(key, state));
        el
    }
}

#[cfg(test)]
#[path = "presence_tests.rs"]
mod tests;
