//! 32 px menu entry for popover menus.
//! Props: id, label, icon, selected.
//! States: rest, hover (fill fades in at `fast`), pressed, keyboard-focus ring, selected; tab stop.
//! Entry points: `menu_item`, `menu_row` (the same box without hover fill or tab stop: rows of a
//! `nav_menu`, whose single cursor paints the highlight).
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, SharedString, Stateful, div, px};

/// Row of a `nav_menu`: 32 high, no hover fill of its own (the menu cursor highlights it).
pub fn menu_row(id: impl Into<ElementId>, danger: bool, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    div()
        .id(id)
        .h(px(metrics::PICKER_ROW_H))
        .flex_none()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(t.radii.md)
        .border_1()
        .border_color(gpui::transparent_black())
        .text_size(t.text.body)
        .text_color(if danger { c.danger } else { c.text })
        .cursor_pointer()
}

/// Menu entry (32 high) for popover menus.
pub fn menu_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    danger: bool,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    let label: SharedString = label.into();
    div()
        .id(id)
        .h(px(metrics::PICKER_ROW_H))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(t.radii.md)
        .border_1()
        .border_color(gpui::transparent_black())
        .text_size(t.text.body)
        .text_color(if danger { c.danger } else { c.text })
        .cursor_pointer()
        .relative()
        .child(hover_fade(HoverFade {
            hover: c.popover_hover,
            pressed: None,
            radius: t.radii.md,
        }))
        .tab_stop_ring(cx)
        .when(!label.is_empty(), |d| d.child(label))
}
