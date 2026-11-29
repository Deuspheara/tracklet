//! Row motion of collapsing and expanding groups: slots shrink shut or grow back over `BASE`.
//!
//! Owns: `folding_row`.
//! Entry points: called from `render_list_item`.
//! Depends on: `ui::motion` tokens. (Screen-local motion helper: the shared motion layer has the
//! shrinking half, `collapse_out`, only.)
use super::*;
use gpui::{Animation, AnimationExt as _, Pixels};

/// `row` of height `height` closing (`closing`) or opening; `generation` restarts the animation.
pub(super) fn folding_row(
    row: AnyElement,
    closing: bool,
    generation: u64,
    id: Uuid,
    height: Pixels,
) -> AnyElement {
    let key = (id.as_u128() as u64 ^ generation.rotate_left(32)) as usize;
    if closing {
        return ui::motion::collapse_out(
            shared::exit::inert(row, "fold-out", generation, id),
            ("fold-out-anim", key),
            height,
        );
    }
    div()
        .w_full()
        .overflow_hidden()
        .child(row)
        .with_animation(
            ("fold-in-anim", key),
            Animation::new(ui::motion::BASE).with_easing(ui::motion::ease_move),
            move |d, t| d.h(height * t).opacity(t),
        )
        .into_any_element()
}
