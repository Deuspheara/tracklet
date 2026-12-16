//! Overlay enter animation and scrim (honours reduced motion).
//! Props: duration, scrim colour.
//! States: entering (animated), settled; instant when motion is reduced.
//! Entry points: `enter`, `scrim`, `reduce_motion`.
use crate::motion;
use gpui::prelude::*;
use gpui::{Animation, AnimationExt as _, AnyElement, Div, Hsla, div, ease_out_quint};

/// Run `f(el, progress)` over `dur` with the shared ease-out; applies `f(el, 1.0)` when motion is reduced.
pub fn enter(
    el: Div,
    id: impl Into<gpui::ElementId>,
    dur: std::time::Duration,
    f: impl Fn(Div, f32) -> Div + 'static,
) -> AnyElement {
    // The fade out adds an element id above, so an animation here would start over at zero.
    if reduce_motion() || crate::components::overlay_exiting() {
        return f(el, 1.).into_any_element();
    }
    el.with_animation(id, Animation::new(dur).with_easing(ease_out_quint()), f)
        .into_any_element()
}

/// Scrim whose alpha follows the enter animation.
pub fn scrim(color: Hsla, id: &'static str) -> AnyElement {
    let el = div().absolute().top_0().left_0().size_full().bg(color);
    if reduce_motion() || crate::components::overlay_exiting() {
        return el.into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(motion::SLOW).with_easing(ease_out_quint()),
        |el, d| el.opacity(d),
    )
    .into_any_element()
}

/// See [`motion::reduce_motion`]; re-exported here for the overlay code.
pub fn reduce_motion() -> bool {
    motion::reduce_motion()
}
