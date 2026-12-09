//! A selectable tile of an avatar or symbol picker (TRK-270).
//!
//! Owns: `pick_tile`.
//! Entry points: `pick_tile`; callers add `.on_click`.
//! Depends on: `ui` theme.
use super::*;
use gpui::{Div, ElementId, Stateful};

/// A square cell that holds `child`; `selected` draws the accent ring and soft fill. `label` is
/// what assistive technology reads.
pub(crate) fn pick_tile(
    id: impl Into<ElementId>,
    label: String,
    selected: bool,
    size: f32,
    child: impl IntoElement,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    div()
        .id(id)
        .pressable_selected(label, selected)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.22))
        .border_2()
        .border_color(if selected {
            t.colors.accent
        } else {
            gpui::transparent_black()
        })
        .when(selected, |d| d.bg(t.colors.accent_soft))
        .when(!selected, |d| {
            d.hover_bg(t.colors.row_hover, px(size * 0.22))
        })
        .cursor_pointer()
        .child(child)
}
