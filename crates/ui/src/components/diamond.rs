//! Canvas-drawn diamond marker (milestone, start / target dates).
//! Props: size, optional fill, stroke.
//! States: filled / outlined.
//! Entry points: `diamond`.
use gpui::prelude::*;
use gpui::{Hsla, PathBuilder, Pixels, canvas, point, px};

pub(super) fn pt(x: f32, y: f32) -> gpui::Point<Pixels> {
    point(px(x), px(y))
}

/// Diamond marker (milestone / start / target date), filled or outlined, drawn on a canvas.
pub fn diamond(size: f32, fill: Option<Hsla>, stroke: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let (cx0, cy0) = (f32::from(b.origin.x), f32::from(b.origin.y));
            let r = size / 2.;
            let (mx, my) = (cx0 + r, cy0 + r);
            let build = |inset: f32, style: PathBuilder| {
                let mut p = style;
                let r = r - inset;
                p.move_to(pt(mx, my - r));
                p.line_to(pt(mx + r, my));
                p.line_to(pt(mx, my + r));
                p.line_to(pt(mx - r, my));
                p.close();
                p.build().ok()
            };
            if let Some(f) = fill
                && let Some(path) = build(0.5, PathBuilder::fill())
            {
                window.paint_path(path, f);
            }
            if let Some(path) = build(1.0, PathBuilder::stroke(px(1.5))) {
                window.paint_path(path, stroke);
            }
        },
    )
    .size(px(size))
    .flex_none()
}
