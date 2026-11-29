//! 24x14 switch whose off knob is a hollow ring (the display popover).
//! Props: on. States: on (accent track, white knob), off (neutral track, ring knob).
//! Entry points: `hollow_switch`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, div, px};

/// 24x14 switch; off state shows a hollow knob (border only) instead of a filled one.
pub fn hollow_switch(on: bool, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .w(px(24.))
        .h(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(2.))
        .rounded_full()
        .bg(if on {
            t.colors.accent
        } else {
            t.colors.control_active
        })
        .child(
            div()
                .size(px(10.))
                .rounded_full()
                .ml(px(if on { 10. } else { 0. }))
                .when(on, |d| d.bg(t.colors.accent_fg))
                .when(!on, |d| {
                    d.bg(t.colors.raised)
                        .border_1()
                        .border_color(t.colors.text_quaternary)
                }),
        )
}
