//! 34x18 switch (stateful `toggle` and plain `switch`). `toggle` is the foundation's `Switch`
//! (announced on or off, Space and Enter; handle it with `.on_change` and name it with
//! `.accessibility_label`); `switch` only draws, inside a row that handles the click.
//! Props: id, on, disabled.
//! States: rest, hover, pressed, keyboard-focus ring, selected (on; knob slides and the track
//! colour fades at `fast`), disabled; tab stop.
//! Entry points: `toggle`, `switch`.
use super::focus::FocusExt as _;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, div, px};
use gpui_base::Switch;

/// 34x18 switch: 14px knob that slides; on = accent, off = control-active.
pub fn toggle(id: impl Into<ElementId>, on: bool, disabled: bool, cx: &App) -> Switch {
    let t = theme(cx);
    let c = t.colors;
    let off_hover = c.control_active.opacity(0.85);
    Switch::new(id)
        .checked(on)
        .disabled(disabled)
        .w(px(34.))
        .h(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(2.))
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(c.control_active)
        .relative()
        .child(motion::tween(
            "toggle-track",
            if on { 1. } else { 0. },
            motion::FAST,
            move |v| {
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .size_full()
                    .rounded_full()
                    .bg(c.accent.opacity(v))
            },
        ))
        .child(motion::tween(
            "toggle-knob",
            if on { 1. } else { 0. },
            motion::FAST,
            move |v| {
                div()
                    .size(px(14.))
                    .rounded_full()
                    .bg(motion::mix(c.text_secondary, c.accent_fg, v))
                    .ml(px(16. * v))
            },
        ))
        .ring_rounded(px(metrics::CONTROL_H), cx)
        .when(disabled, |d| d.opacity(0.4))
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |s| {
                if on {
                    s.bg(c.accent_hover)
                } else {
                    s.bg(off_hover)
                }
            })
        })
}

/// 34x18 toggle.
pub fn switch(on: bool, cx: &App) -> Div {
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
                .bg(if on {
                    t.colors.accent_fg
                } else {
                    t.colors.text_tertiary
                })
                .ml(px(if on { 10. } else { 0. })),
        )
}
