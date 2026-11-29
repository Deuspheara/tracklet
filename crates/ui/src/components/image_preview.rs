//! Inline image thumbnail, placeholder and preview sizing.
//! Props: w, h, image source / id.
//! States: rest, loading (placeholder).
//! Entry points: `image_preview`, `image_placeholder`, `preview_size`.
use super::icon::icon;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ImageSource, ObjectFit, Stateful, StyledImage, div, img, px};

/// Widest inline preview.
pub const PREVIEW_MAX_W: f32 = 440.;
/// Tallest inline preview (very tall screenshots are cropped by `object_fit`).
pub const PREVIEW_MAX_H: f32 = 320.;

/// Fit `(w, h)` into the preview box, never upscaling.
pub fn preview_size(w: u32, h: u32) -> (f32, f32) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let s = (PREVIEW_MAX_W / w).min(PREVIEW_MAX_H / h).min(1.);
    ((w * s).round(), (h * s).round())
}

/// Inline thumbnail: `w` x `h` logical px (see [`preview_size`]), 8 radius, hairline border.
pub fn image_preview(
    id: impl Into<gpui::ElementId>,
    src: impl Into<ImageSource>,
    w: f32,
    h: f32,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    div()
        .id(id)
        .w(px(w))
        .h(px(h))
        .flex_none()
        .rounded(t.radii.lg)
        .overflow_hidden()
        .border_1()
        .border_color(t.colors.border_subtle)
        .bg(t.colors.raised)
        .cursor_pointer()
        .child(img(src).size_full().object_fit(ObjectFit::Cover))
}

/// Placeholder box while a preview is being fetched.
pub fn image_placeholder(id: impl Into<gpui::ElementId>, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    div()
        .id(id)
        .w(px(PREVIEW_MAX_W))
        .h(px(160.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radii.lg)
        .border_1()
        .border_color(t.colors.border_subtle)
        .bg(t.colors.raised)
        .child(icon("image", 20., t.colors.text_quaternary))
}
