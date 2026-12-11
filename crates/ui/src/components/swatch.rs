//! Round colour swatch for pickers.
//! Props: colour, selected.
//! States: rest, hover, pressed, selected (ring), keyboard-focus ring.
//! Entry points: `swatch`.
use crate::i18n;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, Hsla, Stateful, div, px};

/// Round colour swatch (picker cell).
pub fn swatch(id: impl Into<ElementId>, color: Hsla, selected: bool, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    div()
        .id(id)
        .role(gpui::Role::RadioButton)
        .aria_label(i18n::t(i18n::MAC_UI_COLOUR))
        .aria_toggled(gpui::Toggled::from(selected))
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .cursor_pointer()
        .border_color(if selected {
            c.text
        } else {
            gpui::transparent_black()
        })
        .hover(move |s| s.border_color(c.text_quaternary))
        .focusable()
        .focus_visible(|s| s.border_color(c.border_focus))
        .child(div().size(px(14.)).rounded_full().bg(color))
}
