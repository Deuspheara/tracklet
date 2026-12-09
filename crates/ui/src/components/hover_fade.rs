//! Hover / pressed fill that fades in at the `fast` token (gpui's `.hover` is instant).
//! Props: hover colour, pressed colour, corner radius.
//! States: rest (nothing painted), hover (alpha eases 0 -> 1 over `FAST`; removed instantly on
//! leave), pressed (pressed colour, instant; one step stronger than hover when none is given),
//! keyboard modality (no fill), active drag (no fill).
//! Entry points: `hover_fade` (child overlay), `HoverFade`, `HoverBgExt::hover_bg`, and for list
//! rows `row_band` and `HoverRowExt::hover_row`.
//!
//! The overlay is an absolutely positioned canvas that paints under the siblings added after it,
//! so call `.relative().child(hover_fade(..))` before adding the content. It owns its own
//! hitbox, so it never changes hit-testing of the parent (normal hitbox) and tracks hover through
//! gpui's modality aware `Hitbox::is_hovered`.
use crate::{modality, motion};
use gpui::prelude::*;
use gpui::{
    AnyElement, Hsla, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, canvas, fill, px,
};
use std::cell::Cell;
use std::rc::Rc;
use web_time::Instant;

/// Props of the overlay.
#[derive(Clone, Copy)]
pub struct HoverFade {
    pub hover: Hsla,
    pub pressed: Option<Hsla>,
    pub radius: Pixels,
}

#[derive(Clone)]
struct HoverState {
    hovered: Rc<Cell<bool>>,
    pressed: Rc<Cell<bool>>,
    since: Instant,
    was: bool,
}

/// Overlay child for a hoverable element (see module docs).
pub fn hover_fade(props: HoverFade) -> AnyElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let now = Instant::now();
            let id = gpui::ElementId::from("hover-fade");
            let drag = cx.has_active_drag();
            let state = window.with_global_id(id, |gid, window| {
                window.with_element_state::<HoverState, _>(gid, |st, window| {
                    let mut st = st.unwrap_or_else(|| HoverState {
                        hovered: Rc::new(Cell::new(false)),
                        pressed: Rc::new(Cell::new(false)),
                        since: now,
                        was: false,
                    });
                    let hov = !drag && hitbox.is_hovered(window);
                    if hov != st.was {
                        st.was = hov;
                        st.since = now;
                    }
                    (st.clone(), st)
                })
            });
            let hov = state.was;
            state.hovered.set(hov);
            if !hov {
                state.pressed.set(false);
            }
            let pressed = hov && state.pressed.get();
            let a = motion::hover_alpha(hov.then(|| now - state.since), motion::reduce_motion());
            let color = if pressed {
                let light = crate::theme(cx).mode == crate::Mode::Light;
                props
                    .pressed
                    .unwrap_or_else(|| pressed_fill(props.hover, light))
            } else {
                props.hover.opacity(a)
            };
            if color.a > 0. {
                // A pill's radius asks for more than the shape has: keep its ends round.
                let half = bounds.size.width.min(bounds.size.height) / 2.;
                let radius = props.radius.min(half);
                window.paint_quad(fill(bounds, color).corner_radii(radius));
            }
            if hov && a < 1. {
                window.request_animation_frame();
            }
            let (hovered, pressed_cell) = (state.hovered.clone(), state.pressed.clone());
            let hb = hitbox.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                modality::note_pointer(f32::from(ev.position.x), f32::from(ev.position.y));
                if (!cx.has_active_drag() && hb.is_hovered(window)) != hovered.get() {
                    window.refresh();
                }
            });
            let (hb, pc) = (hitbox.clone(), pressed_cell.clone());
            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, _| {
                if phase.capture() && hb.is_hovered(window) {
                    pc.set(true);
                    window.refresh();
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
                if phase.capture() && pressed_cell.replace(false) {
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .top(px(0.))
    .left(px(0.))
    .size_full()
    .into_any_element()
}

/// The default pressed fill of a hover colour: more opaque when it is a translucent tint, one
/// lightness step further when it is solid.
pub fn pressed_fill(hover: Hsla, light: bool) -> Hsla {
    if hover.a < 1. {
        Hsla {
            a: (hover.a * 1.7).min(1.),
            ..hover
        }
    } else {
        motion::pressed(hover, light)
    }
}

/// Make `el` the containing block of its overlay. An absolute element already is one, and
/// `relative()` would drop it back into the flow, away from where it was placed.
fn contain_overlay<T: gpui::Styled>(mut el: T) -> T {
    if el.style().position != Some(gpui::Position::Absolute) {
        el = el.relative();
    }
    el
}

/// `.hover_bg(color, radius)`: the fading replacement of `.hover(|d| d.bg(color))` for custom rows.
/// Call it before the element's content children (the overlay paints under later siblings).
pub trait HoverBgExt: gpui::Styled + gpui::ParentElement + Sized {
    fn hover_bg(self, color: Hsla, radius: Pixels) -> Self {
        contain_overlay(self).child(hover_fade(HoverFade {
            hover: color,
            pressed: None,
            radius,
        }))
    }
}
impl<T: gpui::Styled + gpui::ParentElement> HoverBgExt for T {}

/// The band behind a row of a list: inset from the page's edges and rounded. Add it as the first
/// child of a `relative` row; give it a fill, or [`hover_fade`] as its child.
pub fn row_band(cx: &gpui::App) -> gpui::Div {
    gpui::div()
        .absolute()
        .top(px(1.))
        .bottom(px(1.))
        .left(px(crate::metrics::ROW_INSET))
        .right(px(crate::metrics::ROW_INSET))
        .rounded(crate::theme(cx).radii.md)
}

/// `.hover_row(cx)`: [`HoverBgExt::hover_bg`] for a row of a list, which lights its band only.
pub trait HoverRowExt: gpui::Styled + gpui::ParentElement + Sized {
    fn hover_row(self, cx: &gpui::App) -> Self {
        let t = crate::theme(cx);
        let fill = HoverFade {
            hover: t.colors.row_hover,
            pressed: None,
            radius: t.radii.md,
        };
        contain_overlay(self).child(gpui::ParentElement::child(row_band(cx), hover_fade(fill)))
    }
}
impl<T: gpui::Styled + gpui::ParentElement> HoverRowExt for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hover_fill_keeps_an_absolute_row_where_it_was_put() {
        let color = Hsla::default();
        let mut placed = gpui::div().absolute().hover_bg(color, px(0.));
        let position = gpui::Styled::style(&mut placed).position;
        assert_eq!(position, Some(gpui::Position::Absolute));
        let mut flowing = gpui::div().hover_bg(color, px(0.));
        let position = gpui::Styled::style(&mut flowing).position;
        assert_eq!(position, Some(gpui::Position::Relative));
    }

    #[test]
    fn pressed_is_always_visibly_different_from_hover() {
        let dark = crate::Theme::dark().colors.control_hover;
        assert!(pressed_fill(dark, false).l > dark.l);
        let light = crate::Theme::light().colors.control_hover;
        assert!(pressed_fill(light, true).l < light.l);
        for theme in [crate::Theme::dark(), crate::Theme::light()] {
            let tint = theme.colors.row_hover;
            assert!(pressed_fill(tint, false).a > tint.a);
        }
    }
}
