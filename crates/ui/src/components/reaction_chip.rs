//! Reaction chip: one emoji and how many people reacted with it, 24 px pill.
//! Props: id (unique among siblings), emoji, count, mine.
//! States: rest, hover (fill fades in at `fast`), pressed, keyboard-focus ring, tab stop, own
//! (accent fill and border, easing in and out at `fast` when toggled).
//! Entry points: `reaction_chip` (add `.on_click` / `.tooltip` at the call site).
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, FontWeight, SharedString, Stateful, div, px};

/// Height of a chip (and of the add button beside it).
pub const REACTION_CHIP_H: f32 = 24.;

/// A reaction pill; highlighted when `mine`.
pub fn reaction_chip(
    id: impl Into<SharedString>,
    emoji: impl Into<SharedString>,
    count: usize,
    mine: bool,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    let id: SharedString = id.into();
    let emoji: SharedString = emoji.into();
    let own = ElementId::Name(format!("{id}-own").into());
    let radius = px(REACTION_CHIP_H / 2.);
    div()
        .id(ElementId::Name(id))
        .role(gpui::Role::Button)
        .aria_label(format!("{emoji} {count}"))
        .aria_toggled(gpui::Toggled::from(mine))
        .relative()
        .h(px(REACTION_CHIP_H))
        .flex_none()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(radius)
        .border_1()
        .border_color(c.border_strong)
        .cursor_pointer()
        .child(hover_fade(HoverFade {
            hover: c.row_hover,
            pressed: Some(c.control_active),
            radius,
        }))
        .child(motion::tween(
            own,
            if mine { 1. } else { 0. },
            motion::FAST,
            move |v| {
                // Drawn over the resting border (hence the 1 px outset).
                div()
                    .absolute()
                    .top(px(-1.))
                    .bottom(px(-1.))
                    .left(px(-1.))
                    .right(px(-1.))
                    .rounded(radius)
                    .border_1()
                    .border_color(c.accent)
                    .bg(c.accent_soft)
                    .opacity(v)
            },
        ))
        .tab_stop_ring_rounded(radius, cx)
        .child(
            div()
                .relative()
                .text_size(px(13.))
                .line_height(px(16.))
                .child(emoji),
        )
        .child(
            div()
                .relative()
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(if mine { c.text } else { c.text_tertiary })
                .child(count.to_string()),
        )
}
