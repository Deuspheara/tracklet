//! Draw only what a scrolled area can show. An entry outside the window becomes a spacer of its
//! own height, so the content height, the scrollbar and every offset stay as if all were drawn.
//!
//! Owns: `window_of`, `shows`, `spaced`, `Item`.
//! Entry points: the inbox list and the board.
//! Depends on: nothing of the app.
use super::*;
use std::ops::Range;

/// Drawn beyond each edge, so a fast scroll or a small resize never shows a hole.
const OVERSCAN: f32 = 240.;

/// One entry of a scrolled column.
pub(crate) enum Item {
    Shown(AnyElement),
    /// Off screen: only its height matters.
    Skipped(f32),
}

/// The stretch of content to draw: `offset` is the scroll handle's (negative once scrolled),
/// `viewport` at least the visible extent (the window's will do), `content` the full extent.
pub(crate) fn window_of(offset: f32, viewport: f32, content: f32) -> Range<f32> {
    // Content that shrank under the offset is pulled back by the layout: follow it.
    let start = (-offset).min(content - viewport).max(0.);
    (start - OVERSCAN)..(start + viewport + OVERSCAN)
}

/// Whether an entry at `at`, `size` long, is inside `window`.
pub(crate) fn shows(window: &Range<f32>, at: f32, size: f32) -> bool {
    at + size > window.start && at < window.end
}

/// The elements of `items`, each run of skipped entries merged into one spacer. `gap` is the flex
/// gap of the column, which the spacer swallows between the entries it stands for.
pub(crate) fn spaced(items: Vec<Item>, gap: f32) -> Vec<AnyElement> {
    let mut out = Vec::new();
    let mut run: Option<f32> = None;
    let spacer = |h: f32| div().flex_none().h(px(h)).into_any_element();
    for item in items {
        match item {
            Item::Skipped(h) => run = Some(run.map_or(h, |sum| sum + gap + h)),
            Item::Shown(el) => {
                out.extend(run.take().map(spacer));
                out.push(el);
            }
        }
    }
    out.extend(run.map(spacer));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_follows_the_offset_and_never_passes_the_end() {
        assert_eq!(window_of(0., 500., 10_000.), -240.0..740.);
        assert_eq!(window_of(-1000., 500., 10_000.), 760.0..1740.);
        // Offset left over from a longer list.
        assert_eq!(window_of(-9000., 500., 2000.), 1260.0..2240.);
        assert_eq!(window_of(-50., 500., 100.), -240.0..740.);
    }

    #[test]
    fn only_entries_touching_the_window_show() {
        let w = 100.0..200.;
        assert!(!shows(&w, 40., 60.));
        assert!(shows(&w, 41., 60.));
        assert!(shows(&w, 199., 60.));
        assert!(!shows(&w, 200., 60.));
    }
}
