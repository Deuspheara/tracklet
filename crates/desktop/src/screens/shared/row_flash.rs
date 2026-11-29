//! Row feedback overlay: a short dip-and-return on the destination row, optionally with a highlight.
//!
//! Owns: `row_flash` (child overlay for list rows and board cards).
//! Used for: status change (row lands in its new group), a newly created issue, a card dropped on
//! the board (settle). Flashes are registered by `ui::motion::flash`; reduced motion shows nothing.
use super::*;
use gpui::{Animation, AnimationExt as _};

/// Overlay child for a row / card whose issue was just changed or created, or `None` when no
/// flash is running. Add it as the LAST child of a `relative()` row (it paints over the content). `radius` matches the row.
pub(crate) fn row_flash(
    id: Uuid,
    radius: gpui::Pixels,
    base: gpui::Hsla,
    highlight: Option<gpui::Hsla>,
) -> Option<AnyElement> {
    if ui::motion::reduce_motion() {
        return None;
    }
    let start = ui::motion::flash_start(id.as_u128())?;
    let key = id.as_u128() as usize ^ start as usize;
    let fade = highlight.map(|h| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(radius)
            .bg(h)
            .with_animation(
                ("row-flash", key),
                Animation::new(ui::motion::FLASH).with_easing(gpui::ease_out_quint()),
                |d, p| d.opacity(0.5 * (1. - p)),
            )
    });
    // Opacity pulse of the destination row: the row dips towards the surface and comes back.
    let pulse = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded(radius)
        .bg(base)
        .with_animation(
            ("row-pulse", key),
            Animation::new(ui::motion::BASE).with_easing(ui::motion::ease_enter),
            |d, p| d.opacity(0.55 * (1. - p)),
        );
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .children(fade)
            .child(pulse)
            .into_any_element(),
    )
}
