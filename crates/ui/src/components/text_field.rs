//! Bordered text field around `TextInput`, field state and inline error.
//! Props: input entity, `FieldState` (focused / error / disabled), message.
//! States: rest, hover, focus (border), error, disabled.
//! Entry points: `text_field`, `field_error`.
use super::icon::icon;
use crate::input::TextInput;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, ElementId, Entity, SharedString, Stateful, div, px};

/// State flags of a text field.
#[derive(Clone, Copy, Default)]
pub struct FieldState {
    pub error: bool,
    pub disabled: bool,
}

/// Bordered text field around a [`TextInput`]. `focused` (caller-computed) turns the border
/// `border_focus` while typing (any modality).
#[allow(clippy::too_many_arguments)]
pub fn text_field(
    id: impl Into<ElementId>,
    focused: bool,
    input: &Entity<TextInput>,
    lead: Option<&str>,
    trailing: Option<AnyElement>,
    state: FieldState,
    h: Option<f32>,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    let target = input.clone();
    let multiline = h.is_some_and(|h| h > 40.);
    div()
        .id(id)
        .accessibility_id("silent")
        .when_some(h, |d, h| d.h(px(h)))
        .when(h.is_none(), |d| d.h(px(32.)))
        .w_full()
        .px(px(10.))
        .flex()
        .gap(px(8.))
        .when(multiline, |d| d.pt(px(8.)).items_start())
        .when(!multiline, |d| d.items_center())
        .rounded(t.radii.md)
        .border_1()
        .border_color(if state.error {
            c.danger
        } else {
            c.border_strong
        })
        .bg(c.input)
        .text_size(t.text.body)
        .text_color(c.text)
        .when(!state.error, |d| {
            d.hover(move |s| s.border_color(c.text_quaternary))
                .when(focused, move |s| s.border_color(c.border_focus))
        })
        .when(state.disabled, |d| d.opacity(0.4))
        .when(!state.disabled, |d| {
            d.on_click(move |_, window, cx| target.update(cx, |i, cx| i.focus(window, cx)))
        })
        .children(lead.map(|n| div().flex_none().child(icon(n, 14., c.text_quaternary))))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(state.disabled, |d| d.opacity(0.9))
                .child(input.clone()),
        )
        .children(trailing)
}

/// Inline validation message under a field (12px, danger).
pub fn field_error(msg: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .mt(px(6.))
        .text_size(t.text.small)
        .text_color(t.colors.danger)
        .child(msg.into())
}
