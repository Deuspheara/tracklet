//! A floating card of a side rail: the rail itself draws nothing, its cards do.
//! Props: none; add the rows.
//! States: rest. Rows inside hover with `Colors.card_hover`.
//! Entry points: `rail_card`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, div, px};

/// A card as wide as its rail and as tall as what is in it.
pub fn rail_card(cx: &App) -> Div {
    let t = theme(cx);
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .p(px(metrics::BAR_PAD))
        .rounded(t.radii.xl)
        .border_1()
        .border_color(t.colors.border_subtle)
        .bg(t.colors.card)
}
