//! Eases the height of a modal's result list when its rows change (command palette), so the
//! panel grows and shrinks instead of jumping. The rows swap at once.
//!
//! Owns: `eased_list`.
//! Entry points: `eased_list` (palette overlay).
//! Depends on: `ui::motion::tween`. Not allowed: knowing what the rows are.
use super::*;

/// `list` at the height of its rows (`natural`, at most `max`), easing to a new height over
/// `fast`. It still shrinks in a short window (`min_h_0` on the list).
pub(crate) fn eased_list(
    id: &'static str,
    natural: f32,
    max: f32,
    list: impl Styled + StatefulInteractiveElement + gpui::Element,
    handle: &gpui::ScrollHandle,
) -> AnyElement {
    let handle = handle.clone();
    ui::motion::tween(id, natural.clamp(0., max), ui::motion::FAST, move |h| {
        list.h(px(h)).with_scrollbar_for(&handle)
    })
    .into_any_element()
}
