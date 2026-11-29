//! The bar under a page's location bar: its tabs on the left, the controls of what it shows on
//! the right; and the round buttons of both bars: filled in the view bar, bare in the location bar.
//! Props: button id, icon, label, whether it is on.
//! States of a button: rest (filled, hairline), hover (lighter fill fades in), pressed, on (the
//! strongest fill), keyboard-focus ring.
//! A button of an icon alone needs a name: `.tooltip_with_shortcut` or `.accessibility_label`.
//! A pointer press does not move the keyboard onto a button; Tab does.
//! Entry points: `view_bar`, `bar_button`, `bar_text_button`, `bare_button`, `bare_text_button`.
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use super::icon::icon;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, FontWeight, SharedString, div, px, transparent_black};
use gpui_base::Button;

/// The bar itself: add the tab row, a `flex_1` spacer and the controls.
pub fn view_bar() -> Div {
    div()
        .h(px(metrics::BAR_H))
        .flex_none()
        .w_full()
        .px(px(metrics::BAR_PAD))
        .flex()
        .items_center()
        .gap(px(6.))
}

fn round(id: impl Into<ElementId>, cx: &App) -> Button {
    let t = theme(cx);
    let radius = px(metrics::CONTROL_H / 2.);
    Button::new(id)
        .line_height(gpui::phi())
        .h(px(metrics::CONTROL_H))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius)
        .border_1()
        .border_color(t.colors.border_panel)
        .bg(t.colors.control)
        .cursor_pointer()
        .relative()
        // A click leaves the keyboard with the page (the list keeps its keys, and a menu opened
        // from here gives focus back to it); Tab still reaches the button.
        .capture_any_mouse_down(|_, window, _| window.prevent_default())
        .child(hover_fade(HoverFade {
            hover: t.colors.control_hover,
            pressed: Some(t.colors.control_active),
            radius,
        }))
        .ring_rounded(radius, cx)
}

/// A round button of an icon alone; `on` fills it (an open panel or menu).
pub fn bar_button(id: impl Into<ElementId>, name: &str, on: bool, cx: &App) -> Button {
    let t = theme(cx);
    let c = t.colors;
    round(id, cx)
        .w(px(metrics::CONTROL_H))
        .when(on, |d| d.bg(c.control_active))
        .child(
            div()
                .relative()
                .child(icon(name, 14., if on { c.text } else { c.text_tertiary })),
        )
}

/// A round button with words, and an icon before them if it has one.
pub fn bar_text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    lead: Option<&'static str>,
    cx: &App,
) -> Button {
    let t = theme(cx);
    let c = t.colors;
    let label: SharedString = label.into();
    round(id, cx)
        .accessibility_label(label.clone())
        .px(px(11.))
        .gap(px(6.))
        .text_size(t.text.small)
        .font_weight(FontWeight(500.))
        .text_color(c.text_tertiary)
        .children(lead.map(|n| div().relative().child(icon(n, 14., c.text_tertiary))))
        .child(div().relative().child(label))
}

/// [`bar_button`] without a fill or hairline of its own, for the location bar.
pub fn bare_button(id: impl Into<ElementId>, name: &str, on: bool, cx: &App) -> Button {
    let button = bar_button(id, name, on, cx).border_color(transparent_black());
    if on {
        button
    } else {
        button.bg(transparent_black())
    }
}

/// [`bar_text_button`] without a fill or hairline of its own, for the location bar.
pub fn bare_text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    lead: Option<&'static str>,
    cx: &App,
) -> Button {
    bar_text_button(id, label, lead, cx)
        .bg(transparent_black())
        .border_color(transparent_black())
}
