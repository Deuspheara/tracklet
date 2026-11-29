//! Loading placeholders: skeleton block with shimmer and the spinner.
//! Props: key (unique among the placeholders painted together), size, radius (skeleton); row count (skeleton rows); size, colour (spinner).
//! States: shimmering (opacity pulses over `SHIMMER`), static `raised` fill when motion is
//! reduced; spinner keeps turning (it conveys activity) unless the platform flag stops it.
//! Entry points: `skeleton`, `skeleton_rows`, `spinner`.
use super::icon::icon;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Div, Hsla, Pixels, Transformation, div,
    percentage, pulsating_between, px,
};

/// Rounded placeholder block for loading-from-local states (cold start only). `w = None` fills
/// the available width. `key` tells apart the blocks painted together.
pub fn skeleton(key: usize, w: Option<f32>, h: f32, radius: Pixels, cx: &App) -> AnyElement {
    let t = theme(cx);
    let block = div()
        .h(px(h))
        .flex_none()
        .rounded(radius)
        .bg(t.colors.raised)
        .map(|d| match w {
            Some(w) => d.w(px(w)),
            None => d.w_full(),
        });
    if motion::reduce_motion() {
        return block.into_any_element();
    }
    block
        .with_animation(
            ("skeleton-shimmer", key),
            Animation::new(motion::SHIMMER)
                .repeat()
                .with_easing(pulsating_between(0.45, 1.)),
            |el, d| el.opacity(d),
        )
        .into_any_element()
}

/// Issue-list shaped placeholder: `n` rows of 44 px (glyph, id, title) for a list that has no
/// local data yet.
pub fn skeleton_rows(n: usize, cx: &App) -> Div {
    let t = theme(cx);
    div().w_full().flex().flex_col().children((0..n).map(|i| {
        // Uneven title lengths, repeating, so it reads as text rather than a table.
        let title = [320., 220., 400., 270., 180.][i % 5];
        div()
            .h(px(44.))
            .px(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .child(skeleton(i * 4, Some(14.), 14., t.radii.sm, cx))
            .child(skeleton(i * 4 + 1, Some(52.), 10., t.radii.sm, cx))
            .child(skeleton(i * 4 + 2, Some(14.), 14., t.radii.md, cx))
            .child(skeleton(i * 4 + 3, Some(title), 10., t.radii.sm, cx))
    }))
}

/// Circular spinner glyph (`icons/spinner.svg`) turning once per `SPIN`.
pub fn spinner(size: f32, color: Hsla) -> AnyElement {
    icon("spinner", size, color)
        .with_animation(
            "spinner-turn",
            Animation::new(motion::SPIN).repeat(),
            |s, d| s.with_transformation(Transformation::rotate(percentage(d))),
        )
        .into_any_element()
}
