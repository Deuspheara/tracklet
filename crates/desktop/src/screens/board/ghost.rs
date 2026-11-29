//! The lifted card that follows the pointer during a drag.
//!
//! Owns: `CardGhost`.
//! Entry points: built by a card's drag start.
//! Depends on: `card::{card_frame, card_body}`.
use super::card::{card_body, card_frame};
use super::props::{CARD_W, CardData, CardProps};
use super::*;

/// Opacity of the lifted card (interactions.md 6.2).
const LIFT_OPACITY: f32 = 0.95;

/// Drag view: a copy of the card with a floating shadow.
pub(super) struct CardGhost {
    pub data: CardData,
    pub props: CardProps,
}

impl Render for CardGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let body = card_body(&self.data, self.props, None, cx);
        card_frame(cx)
            .w(px(CARD_W))
            .bg(t.colors.raised)
            .border_color(t.colors.border_strong)
            .shadow_lg()
            .opacity(LIFT_OPACITY)
            .font_family(ui::FONT_UI)
            .text_color(t.colors.text)
            .text_size(t.text.body)
            .children(body)
    }
}
