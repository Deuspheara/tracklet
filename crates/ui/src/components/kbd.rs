//! Keycap chips (`kbd`, `shortcut_chip`).
//! Props: label.
//! States: rest only.
//! Entry points: `kbd`, `shortcut_chip`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, SharedString, div, px};

/// Keycap showing `label` (18 px, hairline border).
pub fn kbd(label: impl Into<SharedString>, cx: &gpui::App) -> impl IntoElement {
    let t = theme(cx);
    div()
        .px(px(5.))
        .h(px(18.))
        .min_w(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(t.colors.border)
        .text_size(t.text.micro)
        .text_color(t.colors.muted)
        .child(label.into())
}

/// Small keycap-like chip used for the action letter in search rows (`S`, `P`, `A`, `L`).
pub fn shortcut_chip(label: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(4.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(t.colors.border_strong)
        .text_size(t.text.kbd)
        .text_color(t.colors.text_tertiary)
        .child(label.into())
}
