//! Initial-letter avatar (round for people, rounded square for agents).
//! Props: name, is_agent, size px.
//! States: rest only (static).
//! Entry points: `avatar`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{div, px};

/// Initial-letter avatar: round for people, rounded square for agents.
pub fn avatar(name: &str, is_agent: bool, size: f32) -> impl IntoElement {
    let initial = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let el = div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg({
            // Solid, saturated fill with white initials: must not read as disabled.
            let mut c = avatar_color(name);
            c.s = 0.55;
            c.l = 0.42;
            c
        })
        .text_size(px((size * 0.5).max(10.)))
        .font_weight(gpui::FontWeight(500.))
        .text_color(AVATAR_INK)
        .child(initial);
    if is_agent {
        el.rounded(px(size * 0.28))
    } else {
        el.rounded_full()
    }
}
