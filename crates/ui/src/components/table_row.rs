//! Table header cell, hoverable row and group band.
//! Props: id, height, label / count.
//! States: rest, hover (fill fades in at `fast`; suppressed in keyboard modality).
//! Entry points: `th`, `table_row`, `group_row`.
use super::hover_fade::{HoverFade, hover_fade};
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, FontWeight, SharedString, Stateful, div, px};

/// Table header cell: 12px tertiary label.
pub fn th(label: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex_none()
        .text_size(t.text.small)
        .font_weight(FontWeight(450.))
        .text_color(t.colors.text_tertiary)
        .child(label.into())
}

/// Table / list row with hover state and a bottom hairline.
pub fn table_row(id: impl Into<ElementId>, h: f32, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    div()
        .id(id)
        .h(px(h))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(c.border_subtle)
        .text_size(t.text.body)
        .text_color(c.text)
        .relative()
        .child(hover_fade(HoverFade {
            hover: c.row_hover,
            pressed: None,
            radius: t.radii.md,
        }))
}

/// Tinted band that groups table rows (`Active 1`).
pub fn group_row(label: &str, count: usize, h: f32, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .h(px(h))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .rounded(t.radii.md)
        .bg(t.colors.group_header)
        .text_size(t.text.small)
        .text_color(t.colors.text_secondary)
        .child(label.to_string())
        .child(
            div()
                .text_color(t.colors.text_quaternary)
                .child(count.to_string()),
        )
}
