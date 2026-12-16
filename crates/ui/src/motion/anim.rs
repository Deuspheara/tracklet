//! Element helpers on top of gpui animations: enters (`fade_in`, `slide_fade_in`),
//! exits (`fade_out`, `collapse_out`) and press feedback (`pressed_scale`). Durations come from the tokens in
//! `ui::motion`; with reduced motion (`reduce_motion`) enters render the final state at once.
//!
//! Owns: the helpers below. Entering elements must be absolutely positioned or otherwise tolerate
//! a 4-6px margin nudge (popovers, panels, toasts): travel is applied through margins.
use super::{
    BASE, Dir, EXIT_BASE, ease_enter, ease_exit, ease_move, plan, reduce_motion, slide_offset,
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, ElementId, IntoElement, ParentElement as _, Pixels,
    StyleRefinement, Styled, px,
};
use std::time::Duration;

fn with_offset<E: Styled>(el: E, dx: f32, dy: f32) -> E {
    el.ml(px(dx)).mt(px(dy))
}

/// Opacity 0 -> 1 over `dur` (ease-out). Final state at once when motion is reduced.
pub fn fade_in<E>(el: E, id: impl Into<ElementId>, dur: Duration) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    let p = plan(
        dur,
        0.,
        reduce_motion() || crate::components::overlay_exiting(),
    );
    if p.dur.is_zero() {
        return el.into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(p.dur).with_easing(ease_enter),
        |el, d| el.opacity(d),
    )
    .into_any_element()
}

/// Fade plus `px` of travel in direction `dir` (a popover below its anchor enters `Dir::Down`).
pub fn slide_fade_in<E>(
    el: E,
    id: impl Into<ElementId>,
    dir: Dir,
    travel: f32,
    dur: Duration,
) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    let p = plan(
        dur,
        travel,
        reduce_motion() || crate::components::overlay_exiting(),
    );
    if p.dur.is_zero() {
        return el.into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(p.dur).with_easing(ease_enter),
        move |el, d| {
            let (dx, dy) = slide_offset(dir, p.slide, d);
            with_offset(el.opacity(d), dx, dy)
        },
    )
    .into_any_element()
}

/// Opacity 1 -> 0 over `dur` with the exit ease-in (exits: `EXIT_FAST` / `EXIT_BASE`). Used on
/// elements that stay mounted for the exit (toast auto-dismiss).
pub fn fade_out<E>(el: E, id: impl Into<ElementId>, dur: Duration) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    if reduce_motion() || dur.is_zero() {
        return el.opacity(0.).into_any_element();
    }
    el.with_animation(id, Animation::new(dur).with_easing(ease_exit), |el, d| {
        el.opacity(1. - d)
    })
    .into_any_element()
}

/// Remaining (height, opacity) fractions of a row leaving a list at progress `t` of `BASE`: the
/// fade finishes at `EXIT_BASE` while the slot closes over the whole of `BASE`.
pub fn collapse_phase(t: f32) -> (f32, f32) {
    let t = t.clamp(0., 1.);
    let fade = t * BASE.as_secs_f32() / EXIT_BASE.as_secs_f32();
    (1. - ease_move(t), 1. - ease_exit(fade.min(1.)))
}

/// A row of height `height` leaving a list (`collapse_phase` over `BASE`). With reduced motion
/// nothing is left of it.
pub fn collapse_out(el: impl IntoElement, id: impl Into<ElementId>, height: Pixels) -> AnyElement {
    if reduce_motion() {
        return gpui::Empty.into_any_element();
    }
    gpui::div()
        .w_full()
        .flex_none()
        .overflow_hidden()
        .h(height)
        .child(el)
        .with_animation(id, Animation::new(BASE), move |d, t| {
            let (h, a) = collapse_phase(t);
            d.h(height * h).opacity(a)
        })
        .into_any_element()
}

/// Opacity of a pressed 28px+ button: gpui cannot scale an element, so the 0.97 scale of
/// interactions.md 1.8 is expressed as this dim (applied by `pressed_scale`).
pub const PRESSED_DIM: f32 = 0.9;

/// Press feedback for a button's `.active(...)` style: dim in place of the 0.97 scale.
pub fn pressed_scale(s: StyleRefinement) -> StyleRefinement {
    s.opacity(PRESSED_DIM)
}

/// Linear mix of two colours in HSL (fine for the near-neutral pairs used by switches).
pub fn mix(a: gpui::Hsla, b: gpui::Hsla, t: f32) -> gpui::Hsla {
    let t = t.clamp(0., 1.);
    gpui::Hsla {
        h: super::lerp(a.h, b.h, t),
        s: super::lerp(a.s, b.s, t),
        l: super::lerp(a.l, b.l, t),
        a: super::lerp(a.a, b.a, t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapse_phase_fades_first_and_ends_closed() {
        assert_eq!(collapse_phase(0.), (1., 1.));
        let (h, a) = collapse_phase(EXIT_BASE.as_secs_f32() / BASE.as_secs_f32());
        assert!(
            h > 0. && a.abs() < 1e-3,
            "faded while the slot is still open"
        );
        assert_eq!(collapse_phase(1.), (0., 0.));
    }
}
