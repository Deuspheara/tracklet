//! Project health enum with glyph and pill.
//! Props: `Health` value, size.
//! States: rest only.
//! Entry points: `Health`, `health_glyph`, `health_pill`.
use super::icon::icon;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, Hsla, div, px};

/// Project health derived from progress against the planned dates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    OnTrack,
    AtRisk,
    OffTrack,
}

impl Health {
    /// Human label (`On track`, ...).
    pub fn label(self) -> &'static str {
        match self {
            Health::OnTrack => "On track",
            Health::AtRisk => "At risk",
            Health::OffTrack => "Off track",
        }
    }
    /// Token colour for the health.
    pub fn color(self, cx: &App) -> Hsla {
        let c = theme(cx).colors;
        match self {
            Health::OnTrack => c.ok,
            Health::AtRisk => c.warn,
            Health::OffTrack => c.danger,
        }
    }
}

/// Round health glyph: tinted disc with a trend arrow (16 px in the timeline's property column).
pub fn health_glyph(h: Health, size: f32, cx: &App) -> Div {
    let col = h.color(cx);
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(col.opacity(0.32))
        .child(icon(
            "chart-line",
            (size * 0.62).round(),
            if matches!(h, Health::OnTrack) {
                col
            } else {
                col.opacity(0.95)
            },
        ))
}

/// 20 px high pill: dot + health label (list rows).
pub fn health_pill(h: Health, cx: &App) -> Div {
    let t = theme(cx);
    let col = h.color(cx);
    div()
        .h(px(20.))
        .px(px(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .bg(col.opacity(0.14))
        .text_size(t.text.small)
        .font_weight(gpui::FontWeight(500.))
        .text_color(col)
        .child(div().size(px(6.)).rounded_full().bg(col))
        .child(h.label())
}
