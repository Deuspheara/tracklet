//! Value tween element: eases a number toward a changing target and hands it to a builder.
//! Used for the switch knob slide, progress bar / ring value changes and the check draw.
//!
//! Owns: `TweenCore` (pure), `Tween` (gpui element), `tween`.
//! States: first render sits at the target (no animation on mount); a new target restarts from
//! the current in-flight value; reduced motion jumps to the target.
use super::{ease_enter, lerp, norm, reduce_motion};
use gpui::{
    AnyElement, App, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, SharedString, Window,
};
use std::time::Duration;
use web_time::Instant;

/// Pure tween state (no clock of its own: `now` is passed in).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TweenCore {
    from: f32,
    to: f32,
    start: Instant,
}

impl TweenCore {
    /// At rest on `v`.
    pub fn at(v: f32, now: Instant) -> Self {
        TweenCore {
            from: v,
            to: v,
            start: now,
        }
    }

    /// Current value (ease-out).
    pub fn value(&self, now: Instant, dur: Duration) -> f32 {
        self.value_with(now, dur, ease_enter)
    }

    /// `value` with another easing curve (layout moves use `ease_move`).
    pub fn value_with(&self, now: Instant, dur: Duration, ease: fn(f32) -> f32) -> f32 {
        if self.from == self.to {
            return self.to;
        }
        lerp(
            self.from,
            self.to,
            ease(norm(now.saturating_duration_since(self.start), dur)),
        )
    }

    /// True while moving.
    pub fn running(&self, now: Instant, dur: Duration) -> bool {
        self.from != self.to && now.saturating_duration_since(self.start) < dur
    }

    /// Aim at `target`; restarts from the in-flight value when the target changed.
    pub fn retarget(&mut self, target: f32, now: Instant, dur: Duration) {
        self.retarget_with(target, now, dur, ease_enter);
    }

    /// `retarget` for a tween read with `value_with(.., ease)`.
    pub fn retarget_with(
        &mut self,
        target: f32,
        now: Instant,
        dur: Duration,
        ease: fn(f32) -> f32,
    ) {
        if target != self.to {
            self.from = self.value_with(now, dur, ease);
            self.to = target;
            self.start = now;
        }
    }
}

/// Tween for canvas paint code: state is keyed by `key` (use something unique per instance, such
/// as the paint origin) under the current element path. Returns the current value and keeps
/// frames coming while it moves. Must be called from `paint` / `prepaint`.
pub fn canvas_tween(window: &mut Window, key: String, target: f32, dur: Duration) -> f32 {
    window.with_global_id(ElementId::from(SharedString::from(key)), |gid, window| {
        window.with_element_state(gid, |state: Option<TweenCore>, window| {
            let now = Instant::now();
            let mut st = state.unwrap_or_else(|| TweenCore::at(target, now));
            if reduce_motion() {
                st = TweenCore::at(target, now);
            } else {
                st.retarget(target, now, dur);
            }
            if st.running(now, dur) {
                window.request_animation_frame();
            }
            (st.value(now, dur), st)
        })
    })
}

/// Values of a chart series moving from what was last drawn to a new target.
#[derive(Clone, Debug)]
struct SeriesTween {
    from: Vec<f32>,
    to: Vec<f32>,
    start: Instant,
}

/// Point `i` of the way from `from` to `to` at eased progress `p` (new points grow from the
/// previous last value).
pub fn series_at(from: &[f32], to: &[f32], p: f32) -> Vec<f32> {
    let tail = from.last().copied().unwrap_or(0.);
    to.iter()
        .enumerate()
        .map(|(i, v)| lerp(from.get(i).copied().unwrap_or(tail), *v, p))
        .collect()
}

/// [`canvas_tween`] for a whole series (charts easing to new data).
pub fn canvas_tween_series(
    window: &mut Window,
    key: String,
    target: &[f32],
    dur: Duration,
) -> Vec<f32> {
    window.with_global_id(ElementId::from(SharedString::from(key)), |gid, window| {
        window.with_element_state(gid, |state: Option<SeriesTween>, window| {
            let now = Instant::now();
            let mut st = state.unwrap_or_else(|| SeriesTween {
                from: target.to_vec(),
                to: target.to_vec(),
                start: now,
            });
            let at =
                |st: &SeriesTween| ease_enter(norm(now.saturating_duration_since(st.start), dur));
            if st.to != target {
                st.from = series_at(&st.from, &st.to, at(&st));
                st.to = target.to_vec();
                st.start = now;
            }
            let p = if reduce_motion() { 1. } else { at(&st) };
            if p < 1. && st.from != st.to {
                window.request_animation_frame();
            }
            (series_at(&st.from, &st.to, p), st)
        })
    })
}

/// Element that builds its child with the tweened value; see [`tween`].
pub struct Tween<E> {
    id: ElementId,
    target: f32,
    dur: Duration,
    child: Option<Box<dyn FnOnce(f32) -> E>>,
}

/// Tween `target` over `dur` (state keyed by `id`) and build the child with the current value.
/// ```ignore
/// tween("knob", if on { 1. } else { 0. }, motion::FAST, |v| div().ml(px(16. * v)))
/// ```
pub fn tween<E: IntoElement + 'static>(
    id: impl Into<ElementId>,
    target: f32,
    dur: Duration,
    build: impl FnOnce(f32) -> E + 'static,
) -> Tween<E> {
    Tween {
        id: id.into(),
        target,
        dur,
        child: Some(Box::new(build)),
    }
}

impl<E: IntoElement + 'static> Element for Tween<E> {
    type RequestLayoutState = AnyElement;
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
        let (target, dur) = (self.target, self.dur);
        let build = self.child.take().expect("request_layout runs once");
        window.with_element_state(global_id.unwrap(), |state: Option<TweenCore>, window| {
            let now = Instant::now();
            let mut st = state.unwrap_or_else(|| TweenCore::at(target, now));
            if reduce_motion() {
                st = TweenCore::at(target, now);
            } else {
                st.retarget(target, now, dur);
            }
            let v = st.value(now, dur);
            if st.running(now, dur) {
                window.request_animation_frame();
            }
            let mut el = build(v).into_any_element();
            ((el.request_layout(window, cx), el), st)
        })
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        el: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        el.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        el: &mut AnyElement,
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
    use crate::motion::FAST;

    #[test]
    fn mounts_at_rest_and_moves_on_retarget() {
        let t0 = Instant::now();
        let mut c = TweenCore::at(0., t0);
        assert_eq!(c.value(t0, FAST), 0.);
        assert!(!c.running(t0, FAST));
        c.retarget(1., t0, FAST);
        assert!(c.running(t0, FAST));
        assert_eq!(c.value(t0, FAST), 0.);
        let mid = c.value(t0 + FAST / 2, FAST);
        assert!(mid > 0. && mid < 1.);
        assert_eq!(c.value(t0 + FAST, FAST), 1.);
        assert!(!c.running(t0 + FAST, FAST));
    }

    #[test]
    fn retarget_midway_continues_from_current_value() {
        let t0 = Instant::now();
        let mut c = TweenCore::at(0., t0);
        c.retarget(1., t0, FAST);
        let t1 = t0 + FAST / 3;
        let v = c.value(t1, FAST);
        c.retarget(0., t1, FAST);
        assert_eq!(c.value(t1, FAST), v);
        assert_eq!(c.value(t1 + FAST, FAST), 0.);
    }

    #[test]
    fn series_moves_between_data_sets_and_grows_new_points() {
        assert_eq!(series_at(&[0., 2.], &[2., 4., 6.], 0.), vec![0., 2., 2.]);
        assert_eq!(series_at(&[0., 2.], &[2., 4., 6.], 0.5), vec![1., 3., 4.]);
        assert_eq!(series_at(&[], &[4.], 1.), vec![4.]);
    }

    #[test]
    fn same_target_does_not_restart() {
        let t0 = Instant::now();
        let mut c = TweenCore::at(1., t0);
        c.retarget(1., t0 + FAST, FAST);
        assert_eq!(c, TweenCore::at(1., t0));
    }
}
