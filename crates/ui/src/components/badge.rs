//! Tiny accent-soft text badge.
//! Props: label.
//! States: rest only.
//! Entry points: `badge`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{SharedString, div, px};

/// Tiny accent-soft text badge (15 px high).
pub fn badge(label: impl Into<SharedString>, cx: &gpui::App) -> impl IntoElement {
    let t = theme(cx);
    div()
        .h(px(15.))
        .px(px(4.))
        .flex()
        .items_center()
        .rounded(t.radii.sm)
        .bg(t.colors.accent_soft)
        .text_size(px(9.5))
        .text_color(t.colors.accent)
        .child(label.into())
}
