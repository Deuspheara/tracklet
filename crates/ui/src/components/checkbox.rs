//! 14 px checkboxes: row hover checkbox, form check box, picker checkbox. The form `check_box` is
//! the foundation's `Checkbox` (announced with its state; handle it with `.on_change` and name it
//! with `.accessibility_label`); the other two only draw, inside a row that handles the click.
//! Props: checked, id.
//! States: rest, hover (border), keyboard-focus ring, selected (checked: the check draws in at
//! `fast`; `check_box` also fades its fill); `check_box` is a tab stop.
//! Entry points: `row_checkbox`, `check_box`, `picker_checkbox`.
use super::focus::FocusExt as _;
use super::icon::icon;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{Animation, AnimationExt as _, AnyElement, App, Div, ElementId, div, px};
use gpui_base::Checkbox;

/// The check mark of a box that was just ticked: grows in over `fast` when it appears.
fn tick(color: gpui::Hsla) -> AnyElement {
    let mark = icon("check", 10., color);
    if motion::reduce_motion() {
        return mark.into_any_element();
    }
    mark.with_animation(
        "tick",
        Animation::new(motion::FAST).with_easing(motion::ease_enter),
        |mark, d| {
            mark.with_transformation(
                gpui::Transformation::scale(gpui::size(0.5 + 0.5 * d, 0.5 + 0.5 * d)).with_alpha(d),
            )
        },
    )
    .into_any_element()
}

/// 14px checkbox (hover affordance that replaces the priority glyph; stays when selected).
pub fn row_checkbox(checked: bool, cx: &gpui::App) -> impl IntoElement {
    let t = theme(cx);
    div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if checked {
            t.colors.accent
        } else {
            t.colors.text_quaternary
        })
        .bg(if checked {
            t.colors.accent
        } else {
            gpui::transparent_black()
        })
        .child(if checked {
            tick(t.colors.accent_fg)
        } else {
            div().into_any_element()
        })
}

/// 14px checkbox with hover border and keyboard focus ring.
pub fn check_box(id: impl Into<ElementId>, checked: bool, cx: &App) -> Checkbox {
    let t = theme(cx);
    let c = t.colors;
    let v = if checked { 1. } else { 0. };
    Checkbox::new(id)
        .checked(checked)
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .cursor_pointer()
        .border_color(if checked { c.accent } else { c.border_strong })
        .when(!checked, |d| {
            d.hover(move |s| s.border_color(c.text_tertiary))
        })
        .relative()
        .child(motion::tween("check-fill", v, motion::FAST, move |v| {
            div()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .rounded(px(3.))
                .bg(c.accent.opacity(v))
        }))
        .ring_rounded(px(4.), cx)
        .child(motion::tween("check-mark", v, motion::FAST, move |v| {
            icon("check", 10., c.accent_fg).with_transformation(
                gpui::Transformation::scale(gpui::size(0.5 + 0.5 * v, 0.5 + 0.5 * v)).with_alpha(v),
            )
        }))
}

/// 14px checkbox (accent when checked, radius 4).
pub fn picker_checkbox(checked: bool, cx: &App) -> Div {
    let t = theme(cx);
    let b = div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.));
    if checked {
        b.bg(t.colors.accent).child(tick(t.colors.accent_fg))
    } else {
        b.border_1().border_color(t.colors.border_strong)
    }
}
