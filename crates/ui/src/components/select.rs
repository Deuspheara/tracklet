//! Select-style trigger button (label + chevron).
//! Props: label, open, disabled.
//! States: rest, hover (fill fades in at `fast`), pressed, keyboard-focus ring, open, disabled; tab stop.
//! Assistive technology: a combo box called by its shown value, open or closed (a caller with a
//! caption sets `aria_label`).
//! Entry points: `select_button`.
use super::dialog_card::Observed;
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use super::icon::icon;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, Role, SharedString, Stateful, div, px};
use gpui_base::TestSupportExt as _;

/// Select-style trigger: label + chevron (the menu itself is the caller's popover).
pub fn select_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    w: Option<f32>,
    open: bool,
    cx: &App,
) -> Observed<Stateful<Div>> {
    let label: SharedString = label.into();
    let t = theme(cx);
    let c = t.colors;
    div()
        .id(id)
        .h(px(metrics::CONTROL_H + 4.))
        .when_some(w, |d, w| d.w(px(w)))
        .px(px(10.))
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(if open { c.border_focus } else { c.border_panel })
        .bg(c.control)
        .text_size(t.text.body)
        .text_color(c.text)
        .cursor_pointer()
        .relative()
        .child(hover_fade(HoverFade {
            hover: c.control_hover,
            pressed: None,
            radius: px((metrics::CONTROL_H + 4.) / 2.),
        }))
        .tab_stop_ring_rounded(px((metrics::CONTROL_H + 4.) / 2.), cx)
        .child(label.clone())
        .child(icon("chevron-down", 12., c.text_tertiary))
        .role(Role::ComboBox)
        .aria_label(label)
        .aria_expanded(open)
        .test_support()
}
