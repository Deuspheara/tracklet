//! Icon pop: a glyph that just changed (status, priority) shrinks, overshoots and settles.
//!
//! Owns: `pop_scale` (pure), `Pop`, `pop`. The scale is an SVG paint transform, so nothing moves
//! in layout. First appearance is at rest; reduced motion never pops.
//!
//! ```ignore
//! motion::pop(("row-status", issue), kind, ui::status_glyph(kind, color, 14.))
//! ```
use super::slots::{Slots, frame, key_of};
use super::{SLOW, ease_enter, ease_move, lerp, norm, reduce_motion};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Svg, Transformation, Window, size,
};
use std::cell::RefCell;
use std::hash::Hash;
use web_time::Instant;

/// Size the new glyph starts at.
const FROM: f32 = 0.55;
/// Largest size it reaches before settling.
const PEAK: f32 = 1.25;
/// Share of the duration spent growing.
const RISE: f32 = 0.45;

/// Scale of a popping glyph at progress `t` (0..=1): up past full size, then back.
pub fn pop_scale(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t < RISE {
        lerp(FROM, PEAK, ease_enter(t / RISE))
    } else {
        lerp(PEAK, 1., ease_move((t - RISE) / (1. - RISE)))
    }
}

thread_local! {
    static POPS: RefCell<Slots<()>> = RefCell::new(Slots::default());
}

/// Element returned by [`pop`].
pub struct Pop {
    slot: u64,
    value: u64,
    svg: Option<Svg>,
}

/// `svg`, popping when `value` differs from what `slot` showed the frame before. Name the slot by
/// what the glyph belongs to (an issue id), not by its position.
pub fn pop(slot: impl Hash, value: impl Hash, svg: Svg) -> Pop {
    Pop {
        slot: key_of(slot),
        value: key_of(value),
        svg: Some(svg),
    }
}

impl Element for Pop {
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
        let mut svg = self.svg.take().expect("request_layout runs once");
        if !reduce_motion() {
            let now = Instant::now();
            let change = POPS.with(|s| {
                s.borrow_mut()
                    .observe(self.slot, self.value, frame(), now, false, ())
            });
            if let Some((at, ())) = change {
                let t = norm(now.saturating_duration_since(at), SLOW);
                if t < 1. {
                    let s = pop_scale(t);
                    svg = svg.with_transformation(Transformation::scale(size(s, s)));
                    window.request_animation_frame();
                }
            }
        }
        let mut el = svg.into_any_element();
        let id = el.request_layout(window, cx);
        (id, el)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        el: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        el.prepaint(window, cx);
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
    fn pops_past_full_size_and_settles() {
        assert_eq!(pop_scale(0.), FROM);
        assert!((pop_scale(RISE) - PEAK).abs() < 1e-3);
        assert!((pop_scale(1.) - 1.).abs() < 1e-3);
        assert!(pop_scale(0.7) > 1. && pop_scale(0.7) < PEAK);
    }
}
