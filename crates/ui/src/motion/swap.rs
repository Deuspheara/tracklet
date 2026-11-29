//! Content change transitions: `swap` (a pane fades and settles when what it shows changes) and
//! `Enter` (how it arrives: rise, from the side, cross-fade, count bump).
//!
//! Owns: `Enter`, `Swap`, `swap`. The element passes its child's layout through, so it never
//! changes layout: opacity goes on the child, travel is an element offset applied at prepaint.
//! First appearance is at rest unless `on_mount`; frames are requested only while moving; reduced
//! motion shows the final state at once.
//!
//! ```ignore
//! motion::swap("tab-body", tab as u8, Enter::rise(), div().flex_1().flex().child(body))
//! motion::swap(("count", id), n, Enter::count(), div().child(n.to_string()))
//! ```
use super::slots::{Slots, frame, key_of};
use super::{BASE, FAST, SLIDE_PX, ease_enter, norm, reduce_motion};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Styled, Window, point, px,
};
use std::cell::RefCell;
use std::hash::Hash;
use std::time::Duration;
use web_time::Instant;

/// Travel of a page that arrives (route and tab changes).
pub const PAGE_SLIDE_PX: f32 = 8.;
/// Opacity a page starts from: high enough that a change never reads as a blank flash.
pub const PAGE_FROM: f32 = 0.35;

/// How changed content arrives: offset it starts at, opacity it starts from, and for how long.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Enter {
    pub dx: f32,
    pub dy: f32,
    pub from: f32,
    pub dur: Duration,
}

impl Enter {
    const fn new(dx: f32, dy: f32, from: f32, dur: Duration) -> Self {
        Enter { dx, dy, from, dur }
    }

    /// Fade and rise into place (switching destinations).
    pub const fn rise() -> Self {
        Self::new(0., PAGE_SLIDE_PX, PAGE_FROM, BASE)
    }

    /// Arrive from the right (going forward, drilling in).
    pub const fn from_right() -> Self {
        Self::new(PAGE_SLIDE_PX, 0., PAGE_FROM, BASE)
    }

    /// Arrive from the left (going back, closing).
    pub const fn from_left() -> Self {
        Self::new(-PAGE_SLIDE_PX, 0., PAGE_FROM, BASE)
    }

    /// Quick cross-fade without travel (neighbouring item in the same frame).
    pub const fn fade() -> Self {
        Self::new(0., 0., PAGE_FROM, FAST)
    }

    /// A softer, short fade for content under a header that stays put.
    pub const fn soft() -> Self {
        Self::new(0., SLIDE_PX / 2., 0.6, FAST)
    }

    /// A count or short label that just changed.
    pub const fn count() -> Self {
        Self::new(0., SLIDE_PX, 0.1, BASE)
    }

    /// `(opacity, dx, dy)` after `elapsed`.
    pub fn at(self, elapsed: Duration) -> (f32, f32, f32) {
        let p = ease_enter(norm(elapsed, self.dur));
        let rest = 1. - p;
        (
            self.from + (1. - self.from) * p,
            self.dx * rest,
            self.dy * rest,
        )
    }
}

thread_local! {
    static SWAPS: RefCell<Slots<Enter>> = RefCell::new(Slots::default());
}

/// Element returned by [`swap`].
pub struct Swap<E> {
    slot: u64,
    value: u64,
    enter: Enter,
    on_mount: bool,
    child: Option<E>,
}

/// Show `child` for `value` in `slot`: when the value differs from the previous frame's, the child
/// arrives as `enter` describes. One element per slot and frame.
pub fn swap<E: Styled + IntoElement + 'static>(
    slot: impl Hash,
    value: impl Hash,
    enter: Enter,
    child: E,
) -> Swap<E> {
    Swap {
        slot: key_of(slot),
        value: key_of(value),
        enter,
        on_mount: false,
        child: Some(child),
    }
}

impl<E> Swap<E> {
    /// Also animate when the slot appears (it was not on screen the frame before).
    pub fn on_mount(mut self) -> Self {
        self.on_mount = true;
        self
    }
}

impl<E: Styled + IntoElement + 'static> Element for Swap<E> {
    type RequestLayoutState = (AnyElement, (f32, f32));
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let now = Instant::now();
        let mut child = self.child.take().expect("request_layout runs once");
        let mut offset = (0., 0.);
        if !reduce_motion() {
            let change = SWAPS.with(|s| {
                s.borrow_mut().observe(
                    self.slot,
                    self.value,
                    frame(),
                    now,
                    self.on_mount,
                    self.enter,
                )
            });
            if let Some((at, enter)) = change {
                let elapsed = now.saturating_duration_since(at);
                if elapsed < enter.dur {
                    let (alpha, dx, dy) = enter.at(elapsed);
                    child = child.opacity(alpha);
                    offset = (dx, dy);
                    window.request_animation_frame();
                }
            }
        }
        let mut el = child.into_any_element();
        let id = el.request_layout(window, cx);
        (id, (el, offset))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (el, (dx, dy)): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Whole pixels: sub-pixel travel makes text shimmer.
        let offset = point(px(dx.round()), px(dy.round()));
        window.with_element_offset(offset, |window| el.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (el, _): &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        el.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_starts_offset_and_dim_and_ends_at_rest() {
        let e = Enter::from_right();
        assert_eq!(e.at(Duration::ZERO), (PAGE_FROM, PAGE_SLIDE_PX, 0.));
        assert_eq!(e.at(e.dur), (1., 0., 0.));
        let (a, dx, _) = e.at(e.dur / 4);
        assert!(a > PAGE_FROM && a < 1. && dx > 0. && dx < PAGE_SLIDE_PX);
    }

    #[test]
    fn nothing_is_longer_than_the_slow_token() {
        for e in [
            Enter::rise(),
            Enter::from_left(),
            Enter::from_right(),
            Enter::fade(),
            Enter::soft(),
            Enter::count(),
        ] {
            assert!(e.dur <= crate::motion::SLOW);
        }
    }
}
