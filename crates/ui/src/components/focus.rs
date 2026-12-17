//! Keyboard focus: focus-visible ring, tab stops, arrow-key roving, focus trap with restore.
//! Props: colours (ring), trap key.
//! States: focus-visible only (ring shows for keyboard focus, never after a mouse click: gpui's
//! `focus_visible` follows the last input modality).
//! Entry points: `FocusExt::{tab_stop_ring, tab_stop_ring_rounded}`, `ring_bounds`, `arrow_nav`,
//! `focus_trap`. Sizes: `metrics::{FOCUS_RING_W, FOCUS_RING_OFFSET}`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, BorderStyle, Bounds, Div, Element, ElementId, FocusHandle, GlobalElementId,
    Hsla, InspectorElementId, InteractiveElement, KeyDownEvent, LayoutId, Pixels,
    StatefulInteractiveElement, StrikethroughStyle, StyleRefinement, WeakFocusHandle, Window, px,
};
use std::cell::RefCell;
use std::collections::HashMap;
use web_time::Instant;

/// Border width every ringed control keeps at rest (the ring is measured from its outer edge).
const CONTROL_BORDER: f32 = 1.;

/// Mark carried by the text style of a focus-visible control. gpui gives a child no way to ask
/// whether its parent has keyboard focus, but text styles are inherited, so the ring (a child)
/// reads this: a 0 px strikethrough, which draws nothing.
fn ring_marker() -> StrikethroughStyle {
    StrikethroughStyle {
        thickness: px(0.),
        color: Some(gpui::transparent_white()),
    }
}

/// Focus-visible style of a ringed control: only the marker, no change to the control's own box.
fn focus_ring(mut s: StyleRefinement) -> StyleRefinement {
    s.text.strikethrough = Some(ring_marker());
    s
}

/// Outer bounds of the ring around a control whose padding box is `inner`.
pub fn ring_bounds(inner: Bounds<Pixels>) -> Bounds<Pixels> {
    inner.dilate(px(CONTROL_BORDER
        + metrics::FOCUS_RING_OFFSET
        + metrics::FOCUS_RING_W))
}

/// Draw order of rings among deferred elements: above popovers, so a ring inside one shows.
const RING_PRIORITY: usize = 1000;

/// The ring overlay: absolute (no layout effect), painted outside the control when marked.
fn ring_overlay(radius: Pixels, color: Hsla) -> impl IntoElement {
    let ring = gpui::canvas(
        |_, _, _| (),
        move |inner, _, window, _| {
            let outer = ring_bounds(inner);
            let grow = px(metrics::FOCUS_RING_OFFSET + metrics::FOCUS_RING_W);
            let radius = (radius + grow).min(outer.size.height / 2.);
            #[cfg(test)]
            tests::PAINTED.with(|p| p.borrow_mut().push(outer));
            window.paint_quad(gpui::quad(
                outer,
                radius,
                gpui::transparent_black(),
                px(metrics::FOCUS_RING_W),
                color,
                BorderStyle::Solid,
            ));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    RingWhenMarked(Some(ring.into_any_element()))
}

/// Draws its child only inside a focus-visible control, after the rest of the tree: a parent's
/// border is painted over its children, which would cut a ring that touches it. The clip of the
/// surrounding scroll areas still applies.
struct RingWhenMarked(Option<AnyElement>);

impl Element for RingWhenMarked {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = self.0.as_mut().expect("layout runs before prepaint");
        (child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        if window.text_style().strikethrough == Some(ring_marker())
            && let Some(child) = self.0.take()
        {
            let (offset, mask) = (window.element_offset(), window.content_mask());
            window.defer_draw(child, offset, RING_PRIORITY, Some(mask));
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// Make an interactive element a real tab stop with the keyboard-only focus ring: 1px accent,
/// `FOCUS_RING_OFFSET` away from the control, no layout shift. The control keeps a 1px border
/// (transparent at rest) and must not clip its overflow.
pub trait FocusExt: StatefulInteractiveElement + ParentElement + Sized {
    /// Ringed tab stop for a control with the default (medium) corner radius.
    fn tab_stop_ring(self, cx: &App) -> Self {
        let radius = theme(cx).radii.md;
        self.tab_stop_ring_rounded(radius, cx)
    }

    /// Ringed tab stop for a control whose corners have radius `radius`.
    fn tab_stop_ring_rounded(self, radius: Pixels, cx: &App) -> Self {
        self.focusable().tab_stop(true).ring_rounded(radius, cx)
    }

    /// A tab stop that only marks itself as focused from the keyboard: the ring is drawn by the
    /// `ring_around` among its children.
    fn tab_stop_marked(self) -> Self {
        self.focusable().tab_stop(true).focus_visible(focus_ring)
    }

    /// Only the ring, for a control that manages its own focus (the foundation's controls, which
    /// also leave the tab order while disabled).
    fn ring_rounded(self, radius: Pixels, cx: &App) -> Self {
        let color = theme(cx).colors.border_focus;
        self.focus_visible(focus_ring)
            .child(ring_overlay(radius, color))
    }
}
impl<T: StatefulInteractiveElement + ParentElement> FocusExt for T {}

/// For a row wider than its ring may be: the row takes `tab_stop_marked`, and the part of it the
/// ring goes around (its inset band) holds `ring_around`.
pub fn ring_around(radius: Pixels, cx: &App) -> impl IntoElement {
    ring_overlay(radius, theme(cx).colors.border_focus)
}

/// Arrow keys move focus to the previous / next tab stop (segmented controls, tab bars, menus).
/// `horizontal` picks Left/Right, otherwise Up/Down.
pub fn arrow_nav(el: Div, horizontal: bool) -> Div {
    el.on_key_down(move |ev: &KeyDownEvent, window, cx| {
        let (prev, next) = if horizontal {
            ("left", "right")
        } else {
            ("up", "down")
        };
        if ev.keystroke.modifiers.modified() {
            return;
        }
        let k = ev.keystroke.key.as_str();
        if k == next {
            window.focus_next(cx);
        } else if k == prev {
            window.focus_prev(cx);
        } else {
            return;
        }
        cx.stop_propagation();
    })
}

struct TrapRec {
    handle: FocusHandle,
    seen: Instant,
}

thread_local! {
    /// Last focused element that was not inside a trap (the invoker to return to).
    static LAST_OUTSIDE: RefCell<Option<WeakFocusHandle>> = const { RefCell::new(None) };
    static TRAPS: RefCell<HashMap<&'static str, TrapRec>> = RefCell::new(HashMap::new());
    /// True while a closed overlay is rendered for its exit animation (see `set_trap_exiting`).
    static EXITING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While `on`, traps rendered do not count as "still open" for the Esc focus restore: an overlay
/// that stays mounted for its exit animation must not cancel the hand-back to the invoker.
pub fn set_trap_exiting(on: bool) {
    EXITING.with(|e| e.set(on));
}

/// A closed overlay is being rendered for its exit: its enter animations must not play again.
pub(crate) fn overlay_exiting() -> bool {
    EXITING.with(std::cell::Cell::get)
}

/// A popover built while its closed owner is drawn once more fades out, without being told. Read
/// when it is built: it renders later, after the owner is done.
pub(crate) fn ghost_exit() -> Option<std::time::Duration> {
    overlay_exiting().then_some(crate::motion::EXIT_FAST)
}

/// Take focus into `el` (modal, popover) when it opens, keep Tab / Shift-Tab inside and give
/// focus back to the invoker when Esc closes it. `key` names the trap (one per overlay kind). Call during render; the invoker is
/// recorded at paint time (the last focused element outside the trap).
pub fn focus_trap(el: Div, key: &'static str, cx: &App) -> Div {
    let handle = TRAPS.with(|t| {
        let mut t = t.borrow_mut();
        let rec = t.entry(key).or_insert_with(|| TrapRec {
            handle: cx.focus_handle().tab_stop(false),
            seen: Instant::now(),
        });
        if !EXITING.with(std::cell::Cell::get) {
            rec.seen = Instant::now();
        }
        rec.handle.clone()
    });
    let h = handle.clone();
    let probe_handle = handle.clone();
    // Read while rendering: a closed overlay fading out must not take the keyboard back.
    let leaving = EXITING.with(std::cell::Cell::get);
    el.track_focus(&handle)
        .tab_stop(false)
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |_, _, window, cx| {
                    let focused = window.focused(cx);
                    let outside = focused
                        .as_ref()
                        .is_none_or(|f| !probe_handle.contains(f, window));
                    if outside && let Some(f) = focused {
                        LAST_OUTSIDE.with(|l| *l.borrow_mut() = Some(f.downgrade()));
                    }
                    // Opening takes the keyboard in, unless something inside already has it: a
                    // question asked by a button must not leave Tab and Enter on the page below.
                    let opening = window.with_global_id(key.into(), |id, window| {
                        window.with_element_state(id, |seen: Option<()>, _| (seen.is_none(), ()))
                    });
                    if opening && outside && !leaving {
                        let trap = probe_handle.clone();
                        window.defer(cx, move |window, cx| {
                            if !trap.contains_focused(window, cx) {
                                window.focus(&trap, cx);
                            }
                        });
                    }
                },
            )
            .absolute()
            .size(px(0.)),
        )
        .capture_key_down(move |ev: &KeyDownEvent, window, cx| {
            let k = ev.keystroke.key.as_str();
            if k == "escape" {
                schedule_restore(key, window, cx);
                return;
            }
            if k != "tab" || ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform {
                return;
            }
            if !h.contains_focused(window, cx) {
                return;
            }
            let back = ev.keystroke.modifiers.shift;
            let from = window.focused(cx);
            for _ in 0..256 {
                if back {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                if h.contains_focused(window, cx) {
                    break;
                }
            }
            // Nothing inside takes Tab (a lone search field): the keyboard stays where it was.
            if !h.contains_focused(window, cx)
                && let Some(from) = from
            {
                window.focus(&from, cx);
            }
            cx.stop_propagation();
        })
}

/// Application-wide keyboard focus plumbing (called by `ui::init`): Tab / Shift-Tab move focus
/// between tab stops (gpui binds nothing by default; skipped inside focus traps, which cycle
/// themselves, and in the auth screens, which handle Tab on their own), and the focused element
/// is remembered before every key press so a modal opened by a shortcut can hand focus back to
/// its invoker.
pub fn install_focus_memory(cx: &mut App) {
    cx.intercept_keystrokes(|ev, window, cx| {
        let inside = window
            .focused(cx)
            .map(|f| TRAPS.with(|t| t.borrow().values().any(|r| r.handle.contains(&f, window))))
            .unwrap_or(false);
        if !inside && let Some(f) = window.focused(cx) {
            LAST_OUTSIDE.with(|l| *l.borrow_mut() = Some(f.downgrade()));
        }
        let m = ev.keystroke.modifiers;
        if ev.keystroke.key == "tab"
            && !inside
            && !m.control
            && !m.alt
            && !m.platform
            && !window
                .context_stack()
                .iter()
                .any(|c| c.contains("Auth") || c.contains("TableCell"))
        {
            if m.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
        }
    })
    .detach();
}

fn schedule_restore(key: &'static str, window: &mut Window, cx: &mut App) {
    let esc_at = Instant::now();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor()
                .timer(crate::motion::CLOSE_GRACE)
                .await;
            let _ = cx.update(|window, cx| {
                let closed = TRAPS.with(|t| {
                    t.borrow()
                        .get(key)
                        .map(|r| r.seen <= esc_at)
                        .unwrap_or(false)
                });
                if !closed {
                    return;
                }
                let prev = LAST_OUTSIDE.with(|l| l.borrow_mut().take().and_then(|w| w.upgrade()));
                if let Some(p) = prev {
                    window.focus(&p, cx);
                }
            });
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BtnKind, button};
    use gpui::{Context, Render, TestAppContext, div, point, size};
    use std::cell::RefCell;

    thread_local! {
        /// Rings painted, newest last.
        pub(super) static PAINTED: RefCell<Vec<Bounds<Pixels>>> = const { RefCell::new(Vec::new()) };
    }

    struct One;
    impl Render for One {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().p(px(20.)).child(
                button("only", "Only", BtnKind::Secondary, false, cx)
                    .child(crate::trigger_bounds("only")),
            )
        }
    }

    #[test]
    fn ring_bounds_leave_the_offset_clear() {
        let inner = Bounds::new(point(px(11.), px(11.)), size(px(40.), px(26.)));
        // 1px border + 2px gap + 1px ring on every side.
        assert_eq!(
            ring_bounds(inner),
            Bounds::new(point(px(7.), px(7.)), size(px(48.), px(34.)))
        );
    }

    #[gpui::test]
    fn ring_shows_for_keyboard_focus_without_moving_the_control(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, vcx) = cx.add_window_view(|_, _| One);
        vcx.run_until_parked();
        let at_rest = vcx.update(|_, cx| crate::bounds_of(cx, "only"));
        assert!(PAINTED.with(|p| p.borrow().is_empty()));
        vcx.simulate_keystrokes("tab");
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
        let ring = PAINTED.with(|p| p.borrow().last().copied()).expect("ring");
        let focused = vcx.update(|_, cx| crate::bounds_of(cx, "only"));
        assert_eq!(at_rest, focused, "no layout shift");
        let inner = focused.expect("probe");
        assert_eq!(ring, ring_bounds(inner));
    }
}
