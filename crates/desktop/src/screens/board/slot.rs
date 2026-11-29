//! Drag motion of the board: the dashed drop placeholder opening in a column, the gap closing where
//! it just was, and a dropped card gliding into place.
//!
//! Owns: `placeholder`, `closing_gap`, `settling`. (Screen-local motion helpers on the shared
//! tokens.)
//! Entry points: `column` and `card`.
//! Depends on: `ui::motion` tokens, `state::Settle`.
use super::drop::SLOT_KEY;
use super::props::CARD_GAP;
use super::state::Settle;
use super::*;
use gpui::{Animation, AnimationExt as _, Pixels};

fn animation() -> Animation {
    Animation::new(ui::motion::BASE).with_easing(ui::motion::ease_move)
}

/// The slot the dragged card would drop into, keeping its height. `generation` 0: no entrance.
pub(super) fn placeholder(height: Pixels, generation: u64, cx: &App) -> AnyElement {
    let t = theme(cx);
    let slot = div()
        .w_full()
        .flex_none()
        .h(height)
        .overflow_hidden()
        .rounded(t.radii.lg)
        .border_1()
        .border_dashed()
        .border_color(t.colors.border_strong)
        .bg(t.colors.accent_soft)
        .relative()
        .child(ui::trigger_bounds(SLOT_KEY));
    if generation == 0 || ui::motion::reduce_motion() {
        return slot.into_any_element();
    }
    slot.with_animation(
        ("board-slot-in", generation as usize),
        animation(),
        move |d, p| d.h(height * p).mb(px(-CARD_GAP * (1. - p))),
    )
    .into_any_element()
}

/// The empty space left behind by the placeholder, shrinking as the new one grows, so the cards
/// between them slide.
pub(super) fn closing_gap(height: Pixels, generation: u64) -> Option<AnyElement> {
    if generation == 0 || ui::motion::reduce_motion() {
        return None;
    }
    Some(
        div()
            .w_full()
            .flex_none()
            .h(height)
            .with_animation(
                ("board-slot-out", generation as usize),
                animation(),
                move |d, p| d.h(height * (1. - p)).mb(px(-CARD_GAP * p)),
            )
            .into_any_element(),
    )
}

/// A dropped card moving from its release point into its slot.
pub(super) fn settling(card: AnyElement, s: Settle) -> AnyElement {
    div()
        .relative()
        .w_full()
        .flex_none()
        .child(card)
        .with_animation(
            ("board-settle", s.generation as usize),
            Animation::new(ui::motion::BASE).with_easing(ui::motion::ease_enter),
            move |d, p| d.left(s.offset.x * (1. - p)).top(s.offset.y * (1. - p)),
        )
        .into_any_element()
}
