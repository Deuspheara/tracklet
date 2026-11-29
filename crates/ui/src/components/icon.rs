//! Lucide / own icon by name, tinted.
//! Props: name (`assets/icons/<name>.svg`), size, colour.
//! States: rest only (tint by colour).
//! Entry points: `icon`.
use gpui::prelude::*;
use gpui::{Hsla, SharedString, px};

/// Lucide icon by name (`assets/icons/lucide/<name>.svg`), tinted with `color`.
pub fn icon(name: &str, size: f32, color: Hsla) -> gpui::Svg {
    gpui::svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}
