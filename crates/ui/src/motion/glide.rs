//! Reflow glide: an element that layout moved slides from its old place to the new one (toast
//! stack, reordered items) over `BASE` with the move easing.
//!
//! Owns: `GlideCore` (pure), `Glide`, `glide`. Layout is untouched: the travel is an element
//! offset applied at prepaint. Do not use it inside a scroll container: scrolling moves elements
//! too. Reduced motion jumps.
use super::slots::{frame, key_of};
use super::{BASE, ease_move, norm, reduce_motion};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window, point, px,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use web_time::Instant;

/// Where a gliding element is laid out and how far it is still drawn from there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GlideCore {
    at: (f32, f32),
    from: (f32, f32),
    since: Instant,
    frame: u64,
}

impl GlideCore {
    /// At rest at `at`.
    pub fn new(at: (f32, f32), now: Instant, frame: u64) -> Self {
        GlideCore {
            at,
            from: (0., 0.),
            since: now,
            frame,
        }
    }

    /// Offset left to travel at `now`.
    pub fn offset(&self, now: Instant) -> (f32, f32) {
        let rest = 1. - ease_move(norm(now.saturating_duration_since(self.since), BASE));
        (self.from.0 * rest, self.from.1 * rest)
    }

    /// Layout put the element at `at`: returns the offset to draw it with. An element that was not
    /// drawn the frame before is simply there.
    pub fn place(&mut self, at: (f32, f32), now: Instant, frame: u64) -> (f32, f32) {
        if self.frame + 1 < frame {
            *self = GlideCore::new(at, now, frame);
        } else if at != self.at {
            let o = self.offset(now);
            self.from = (self.at.0 + o.0 - at.0, self.at.1 + o.1 - at.1);
            self.at = at;
            self.since = now;
        }
        self.frame = frame;
        self.offset(now)
    }
}

thread_local! {
    static GLIDES: RefCell<HashMap<u64, GlideCore>> = RefCell::new(HashMap::new());
}

/// Element returned by [`glide`].
pub struct Glide {
    slot: u64,
    child: Option<AnyElement>,
}

/// `child`, sliding whenever layout moves the element named `slot`.
pub fn glide(slot: impl Hash, child: impl IntoElement) -> Glide {
    Glide {
        slot: key_of(slot),
        child: Some(child.into_any_element()),
    }
}

impl Element for Glide {
    type RequestLayoutState = AnyElement;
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
    ) -> (LayoutId, AnyElement) {
        let mut el = self.child.take().expect("request_layout runs once");
        let id = el.request_layout(window, cx);
        (id, el)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        el: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        if reduce_motion() {
            el.prepaint(window, cx);
            return;
        }
        let now = Instant::now();
        let at = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        let (dx, dy) = GLIDES.with(|g| {
            g.borrow_mut()
                .entry(self.slot)
                .or_insert_with(|| GlideCore::new(at, now, frame()))
                .place(at, now, frame())
        });
        if dx.abs() > 0.5 || dy.abs() > 0.5 {
            window.request_animation_frame();
        }
        window.with_element_offset(point(px(dx.round()), px(dy.round())), |window| {
            el.prepaint(window, cx)
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        el: &mut AnyElement,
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
    fn a_move_starts_at_the_old_place_and_ends_at_the_new_one() {
        let t = Instant::now();
        let mut g = GlideCore::new((0., 100.), t, 1);
        assert_eq!(g.place((0., 60.), t, 2), (0., 40.));
        assert_eq!(g.place((0., 60.), t + BASE, 3), (0., 0.));
    }

    #[test]
    fn an_element_that_was_gone_does_not_travel() {
        let t = Instant::now();
        let mut g = GlideCore::new((0., 100.), t, 1);
        assert_eq!(g.place((0., 60.), t, 9), (0., 0.));
    }
}
