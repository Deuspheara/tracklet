//! Open / close a block by animating one of its dimensions: `collapse` (height, for sections and
//! folders; fades with it) and `collapse_x` (width, for side rails). Over `SLOW`, move easing.
//!
//! Owns: `Collapse`, `collapse`, `collapse_x`, `shown_fraction` (pure). Build the child whether
//! open or not: closed and settled it is neither laid out nor painted; open and settled it is
//! passed straight through, so layout is unchanged. The first appearance is at rest; reduced
//! motion jumps.
//!
//! ```ignore
//! motion::collapse(("section", key), open, rows as f32 * 28., section_body)
//! motion::collapse_x("project-rail", open, RAIL_W, panel)
//! ```
use super::{SLOW, TweenCore, ease_move, reduce_motion};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, ParentElement as _, Pixels, Styled as _, Window, div, px,
};
use web_time::Instant;

/// Which dimension closes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Axis {
    Height,
    Width,
}

/// What to draw for an openness `v` (0 closed, 1 open).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shown {
    Nothing,
    Whole,
    Part(f32),
}

/// Classify a tweened openness.
pub fn shown_fraction(v: f32, running: bool) -> Shown {
    if !running && v <= 0. {
        Shown::Nothing
    } else if !running && v >= 1. {
        Shown::Whole
    } else {
        Shown::Part(v.clamp(0., 1.))
    }
}

#[derive(Clone, Copy)]
struct State {
    tween: TweenCore,
    /// Height measured while fully open.
    measured: Option<f32>,
}

/// Element returned by [`collapse`] / [`collapse_x`].
pub struct Collapse {
    id: ElementId,
    axis: Axis,
    open: bool,
    extent: f32,
    child: Option<AnyElement>,
}

/// Height collapse. `natural` is the height used until the open block has been measured once.
pub fn collapse(
    id: impl Into<ElementId>,
    open: bool,
    natural: f32,
    child: impl IntoElement,
) -> Collapse {
    Collapse {
        id: id.into(),
        axis: Axis::Height,
        open,
        extent: natural,
        child: Some(child.into_any_element()),
    }
}

/// Width collapse of a fixed width rail: the rail keeps its width and is revealed from its left.
pub fn collapse_x(
    id: impl Into<ElementId>,
    open: bool,
    width: f32,
    child: impl IntoElement,
) -> Collapse {
    Collapse {
        id: id.into(),
        axis: Axis::Width,
        open,
        extent: width,
        child: Some(child.into_any_element()),
    }
}

impl Element for Collapse {
    /// The element to draw, and whether it is the child itself at full size.
    type RequestLayoutState = (AnyElement, bool);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let target = if self.open { 1. } else { 0. };
        let child = self.child.take().expect("request_layout runs once");
        let (axis, extent) = (self.axis, self.extent);
        window.with_element_state(global_id.unwrap(), |state: Option<State>, window| {
            let now = Instant::now();
            let mut st = state.unwrap_or_else(|| State {
                tween: TweenCore::at(target, now),
                measured: None,
            });
            if reduce_motion() {
                st.tween = TweenCore::at(target, now);
            } else {
                st.tween.retarget_with(target, now, SLOW, ease_move);
            }
            let running = st.tween.running(now, SLOW);
            if running {
                window.request_animation_frame();
            }
            let v = st.tween.value_with(now, SLOW, ease_move);
            let (mut el, whole) = match shown_fraction(v, running) {
                Shown::Nothing => (div().flex_none().into_any_element(), false),
                Shown::Whole => (child, true),
                Shown::Part(v) => {
                    let part = match axis {
                        Axis::Height => div()
                            .flex_none()
                            .w_full()
                            .overflow_hidden()
                            .h(px(st.measured.unwrap_or(extent) * v))
                            .opacity(v)
                            .child(div().w_full().flex().flex_col().child(child)),
                        Axis::Width => div()
                            .flex_none()
                            .h_full()
                            .overflow_hidden()
                            .w(px(extent * v))
                            .child(div().h_full().w(px(extent)).flex().child(child)),
                    };
                    (part.into_any_element(), false)
                }
            };
            ((el.request_layout(window, cx), (el, whole)), st)
        })
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (el, whole): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *whole && self.axis == Axis::Height {
            let h = f32::from(bounds.size.height);
            window.with_element_state(global_id.unwrap(), |state: Option<State>, _| {
                let mut st = state.expect("laid out this frame");
                st.measured = Some(h);
                ((), st)
            });
        }
        el.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (el, _): &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        el.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_states_draw_all_or_nothing() {
        assert_eq!(shown_fraction(0., false), Shown::Nothing);
        assert_eq!(shown_fraction(1., false), Shown::Whole);
        assert_eq!(shown_fraction(0., true), Shown::Part(0.));
        assert_eq!(shown_fraction(0.4, true), Shown::Part(0.4));
    }
}
