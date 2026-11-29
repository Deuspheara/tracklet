//! Line-drawn globe for empty states.
//! Props: none.
//! States: rest only.
//! Entry points: `empty_globe`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, div, px};

/// Line-drawn globe used by empty states.
pub fn empty_globe(cx: &App) -> Div {
    let c = theme(cx).colors;
    div()
        .size(px(92.))
        .relative()
        .rounded_full()
        .border_1()
        .border_color(c.text_tertiary)
        .child(
            div()
                .absolute()
                .top(px(34.))
                .left(px(-1.))
                .w(px(92.))
                .h(px(22.))
                .rounded_full()
                .border_1()
                .border_color(c.text_quaternary),
        )
        .child(
            div()
                .absolute()
                .top(px(-1.))
                .left(px(14.))
                .w(px(62.))
                .h(px(92.))
                .rounded_full()
                .border_1()
                .border_color(c.text_quaternary),
        )
}
