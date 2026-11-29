//! Workflow status glyph (backlog, todo, started, done, canceled).
//! Props: kind 0..=4, colour, size.
//! States: rest; `status_pop` pops when the status of its owner changes.
//! Entry points: `status_icon`, `status_pop`, `status_glyph`.
use super::icon::icon;
use crate::motion;
use gpui::prelude::*;
use gpui::{AnyElement, Hsla, Svg};
use std::hash::Hash;

/// Workflow status glyph (own SVGs). kind: 0 backlog, 1 todo, 2 started, 3 done, 4 canceled.
pub fn status_icon(kind: i64, color: Hsla, size: f32) -> AnyElement {
    status_glyph(kind, color, size).into_any_element()
}

/// [`status_icon`] that pops when `kind` / `color` differ from what `slot` showed before. Name
/// the slot by place and issue, such as `("detail", issue)`.
pub fn status_pop(slot: impl Hash, kind: i64, color: Hsla, size: f32) -> AnyElement {
    let value = (
        kind,
        color.h.to_bits(),
        color.s.to_bits(),
        color.l.to_bits(),
    );
    motion::pop(
        ("status-pop", motion::key_of(slot)),
        value,
        status_glyph(kind, color, size),
    )
    .into_any_element()
}

/// The status glyph as an `Svg` (for `motion::pop` or a transform).
pub fn status_glyph(kind: i64, color: Hsla, size: f32) -> Svg {
    let name = match kind {
        0 => "status-backlog",
        1 => "status-todo",
        2 => "status-progress",
        3 => "status-done",
        _ => "status-canceled",
    };
    icon(name, size, color)
}
