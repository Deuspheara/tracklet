//! Horizontal overflow hint: edge fades towards hidden content and a thin position thumb.
//! Props: the `ScrollHandle` of the scrolling element, the `fade` colour (the surface behind it) and
//! the `thumb` colour. Place it as a later sibling of the scroller inside a `relative` box; it paints
//! in the same frame, takes no pointer events and draws nothing when everything fits.
//! States: fits (nothing), more to the right, more to the left, both.
//! Entry points: `scroll_hint_x`, `thumb_span`.
use gpui::prelude::*;
use gpui::{
    Bounds, Hsla, Pixels, ScrollHandle, canvas, fill, linear_color_stop, linear_gradient, point,
    px, size,
};

/// Height reserved under the scrolled content for the thumb.
pub const SCROLL_HINT_H: f32 = 10.;
const FADE_W: f32 = 28.;
const THUMB_H: f32 = 4.;
const INSET: f32 = 8.;

/// `(left, width)` of the thumb in a track of `view` px, scrolled `offset` of `max` hidden px.
pub fn thumb_span(view: f32, offset: f32, max: f32) -> (f32, f32) {
    let track = (view - INSET * 2.).max(0.);
    let w = (track * view / (view + max)).max(FADE_W).min(track);
    let at = (offset / max).clamp(0., 1.);
    (INSET + at * (track - w), w)
}

/// The overlay for a horizontally scrolling sibling tracked by `handle`.
pub fn scroll_hint_x(handle: ScrollHandle, fade: Hsla, thumb: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |area: Bounds<Pixels>, _, window, _| {
            let max = f32::from(handle.max_offset().x);
            if max <= 0.5 {
                return;
            }
            let offset = (-f32::from(handle.offset().x)).clamp(0., max);
            let strip = |x: Pixels| {
                Bounds::new(
                    point(x, area.top()),
                    size(px(FADE_W), area.size.height - px(SCROLL_HINT_H)),
                )
            };
            let clear = fade.opacity(0.);
            if offset < max - 0.5 {
                window.paint_quad(fill(
                    strip(area.right() - px(FADE_W)),
                    linear_gradient(
                        90.,
                        linear_color_stop(clear, 0.),
                        linear_color_stop(fade, 1.),
                    ),
                ));
            }
            if offset > 0.5 {
                window.paint_quad(fill(
                    strip(area.left()),
                    linear_gradient(
                        90.,
                        linear_color_stop(fade, 0.),
                        linear_color_stop(clear, 1.),
                    ),
                ));
            }
            let (x, w) = thumb_span(f32::from(area.size.width), offset, max);
            window.paint_quad(
                fill(
                    Bounds::new(
                        point(area.left() + px(x), area.bottom() - px(THUMB_H + 3.)),
                        size(px(w), px(THUMB_H)),
                    ),
                    thumb,
                )
                .corner_radii(px(THUMB_H / 2.)),
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_travels_from_the_start_to_the_end_of_the_track() {
        let (x0, w) = thumb_span(1000., 0., 1000.);
        let (x1, _) = thumb_span(1000., 1000., 1000.);
        assert_eq!(x0, INSET);
        assert!((w - 492.).abs() < 0.01);
        assert!((x1 + w - (1000. - INSET)).abs() < 0.01);
    }
}
