//! Donut progress ring and thin progress bar.
//! Props: id (unique under its parent's id), fraction 0..=1, size, colours.
//! Assistive technology reads a progress indicator with its percentage.
//! States: rest; a changed fraction eases over `base` (state keyed by paint position, so a moving
//! or recycled row simply shows its value).
//! Entry points: `progress_ring`, `progress_bar`.
use super::dialog_card::Observed;
use super::diamond::pt;
use crate::i18n;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, Hsla, PathBuilder, Role, Stateful, canvas, div, px};
use gpui_base::TestSupportExt as _;

/// Circular progress (donut): `frac` 0..=1 of the ring in `color` over a `track` ring.
pub fn progress_ring(
    id: &'static str,
    frac: f32,
    size: f32,
    width: f32,
    color: Hsla,
    track: Hsla,
) -> impl IntoElement {
    let ring = canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let frac = motion::canvas_tween(
                window,
                format!(
                    "pr-{}-{}",
                    f32::from(b.origin.x) as i32,
                    f32::from(b.origin.y) as i32
                ),
                frac,
                motion::BASE,
            );
            let r = (size - width) / 2.;
            let (mx, my) = (
                f32::from(b.origin.x) + size / 2.,
                f32::from(b.origin.y) + size / 2.,
            );
            let mut ring = PathBuilder::stroke(px(width));
            ring.move_to(pt(mx, my - r));
            ring.arc_to(pt(r, r), px(0.), true, true, pt(mx, my + r));
            ring.arc_to(pt(r, r), px(0.), true, true, pt(mx, my - r));
            if let Ok(p) = ring.build() {
                window.paint_path(p, track);
            }
            let f = frac.clamp(0., 1.);
            if f <= 0.001 {
                return;
            }
            let mut arc = PathBuilder::stroke(px(width));
            arc.move_to(pt(mx, my - r));
            if f >= 0.999 {
                arc.arc_to(pt(r, r), px(0.), true, true, pt(mx, my + r));
                arc.arc_to(pt(r, r), px(0.), true, true, pt(mx, my - r));
            } else {
                let a = f * std::f32::consts::TAU;
                let (ex, ey) = (mx + r * a.sin(), my - r * a.cos());
                arc.arc_to(pt(r, r), px(0.), a > std::f32::consts::PI, true, pt(ex, ey));
            }
            if let Ok(p) = arc.build() {
                window.paint_path(p, color);
            }
        },
    )
    .size(px(size))
    .flex_none();
    indicator(div().id(id).flex_none().size(px(size)), frac).child(ring)
}

/// Thin horizontal progress bar.
pub fn progress_bar(
    id: &'static str,
    frac: f32,
    w: f32,
    h: f32,
    cx: &App,
) -> Observed<Stateful<Div>> {
    let t = theme(cx);
    let fill = t.colors.accent;
    let bar = div()
        .w(px(w))
        .h(px(h))
        .flex_none()
        .rounded_full()
        .bg(t.colors.border_strong.opacity(0.6))
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let frac = motion::canvas_tween(
                        window,
                        format!(
                            "pb-{}-{}",
                            f32::from(b.origin.x) as i32,
                            f32::from(b.origin.y) as i32
                        ),
                        frac.clamp(0., 1.),
                        motion::BASE,
                    );
                    let w = (f32::from(b.size.width) * frac).max(if frac > 0. { h } else { 0. });
                    let mut fill_b = b;
                    fill_b.size.width = px(w);
                    window.paint_quad(gpui::fill(fill_b, fill).corner_radii(px(h / 2.)));
                },
            )
            .h_full()
            .w_full(),
        );
    indicator(bar.id(id), frac)
}

/// `el` read as a progress indicator at `frac` (0..=1).
fn indicator(el: Stateful<Div>, frac: f32) -> Observed<Stateful<Div>> {
    let percent = (frac.clamp(0., 1.) * 100.).round() as f64;
    el.role(Role::ProgressIndicator)
        .aria_label(i18n::t(i18n::MAC_UI_PROGRESS))
        .aria_numeric_value(percent)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(100.)
        .test_support()
}
