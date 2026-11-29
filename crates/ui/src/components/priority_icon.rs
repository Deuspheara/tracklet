//! Priority glyph (none, urgent, high, medium, low).
//! Props: priority 0-4.
//! States: rest; `priority_pop` pops when the priority of its owner changes.
//! Entry points: `priority_icon`, `priority_pop`, `priority_glyph`.
use super::icon::icon;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{AnyElement, Svg};
use std::hash::Hash;

/// Priority glyph: 0 none (dashes), 1 urgent (orange square), 2 high, 3 medium, 4 low (signal bars).
pub fn priority_icon(p: i64, cx: &gpui::App) -> AnyElement {
    priority_glyph(p, cx).into_any_element()
}

/// [`priority_icon`] that pops when the priority differs from what `slot` showed before.
pub fn priority_pop(slot: impl Hash, p: i64, cx: &gpui::App) -> AnyElement {
    motion::pop(
        ("priority-pop", motion::key_of(slot)),
        p,
        priority_glyph(p, cx),
    )
    .into_any_element()
}

/// The priority glyph as an `Svg` (for `motion::pop` or a transform).
pub fn priority_glyph(p: i64, cx: &gpui::App) -> Svg {
    let t = theme(cx);
    let (name, color) = match p {
        1 => ("priority-urgent", t.colors.urgent),
        2 => ("priority-high", t.colors.text_secondary),
        3 => ("priority-medium", t.colors.text_secondary),
        4 => ("priority-low", t.colors.text_secondary),
        _ => ("priority-none", t.colors.text_quaternary),
    };
    icon(name, 14., color)
}
