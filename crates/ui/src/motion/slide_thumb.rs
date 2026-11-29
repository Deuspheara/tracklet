//! Sliding active indicator of tabs and segmented controls: one fill that travels to the selected
//! item over `BASE`.
//!
//! Owns: `slide_thumb` (the fill, first child of the `relative` container) and `slide_target`
//! (a child of the selected item, which must be `relative`). The thumb finds the target inside
//! its own bounds, so no ids are shared; a thumb that moves with its container does not animate.
//!
//! ```ignore
//! div().relative().child(motion::slide_thumb(fill, radius))
//!     .child(tab.relative().when(selected, |d| d.child(motion::slide_target())))
//! ```
use super::{BASE, canvas_tween};
use gpui::{
    Bounds, Hsla, IntoElement, Pixels, Styled as _, canvas, fill, point, px, size as extent,
};
use std::cell::RefCell;

thread_local! {
    /// Targets reported this frame and not yet claimed by a thumb.
    static TARGETS: RefCell<Vec<Bounds<Pixels>>> = const { RefCell::new(Vec::new()) };
}

/// Most targets kept: one listed under no thumb must not pile up frame after frame.
const CAP: usize = 64;

/// Marks the item the enclosing thumb travels to: fills its parent.
pub fn slide_target() -> impl IntoElement {
    canvas(
        |bounds, _, _| {
            TARGETS.with(|t| {
                let mut t = t.borrow_mut();
                if t.len() >= CAP {
                    t.remove(0);
                }
                t.push(bounds);
            })
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top(px(0.))
    .left(px(0.))
    .size_full()
}

/// The travelling fill: covers its parent and paints under the siblings added after it.
pub fn slide_thumb(color: Hsla, radius: Pixels) -> impl IntoElement {
    canvas(
        |own, _, _| {
            // Anything still listed inside us is from a frame that was never painted.
            TARGETS.with(|t| t.borrow_mut().retain(|b| !own.contains(&b.center())));
        },
        move |own, _, window, _| {
            let Some(target) = TARGETS.with(|t| {
                let mut t = t.borrow_mut();
                let i = t.iter().position(|b| own.contains(&b.center()))?;
                Some(t.swap_remove(i))
            }) else {
                return;
            };
            // Tween relative to the container, keyed by where the container is.
            let key = format!(
                "{}-{}",
                f32::from(own.origin.x) as i32,
                f32::from(own.origin.y) as i32
            );
            let x = canvas_tween(
                window,
                format!("thumb-x-{key}"),
                f32::from(target.origin.x - own.origin.x),
                BASE,
            );
            let w = canvas_tween(
                window,
                format!("thumb-w-{key}"),
                f32::from(target.size.width),
                BASE,
            );
            let rect = Bounds::new(
                point(own.origin.x + px(x), target.origin.y),
                extent(px(w), target.size.height),
            );
            window.paint_quad(fill(rect, color).corner_radii(radius));
        },
    )
    .absolute()
    .top(px(0.))
    .left(px(0.))
    .size_full()
}
