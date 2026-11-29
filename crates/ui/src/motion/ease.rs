//! Pure motion math: easing curves, normalised progress, reduced-motion plans, slide offsets.
//!
//! Owns: `Dir`, `ease_enter`, `ease_exit`, `ease_move`, `norm`, `lerp`, `Plan`, `plan`, `slide_offset`,
//! `hover_alpha`. No gpui types, so everything here is unit-tested without a window.
use super::FAST;
use std::time::Duration;

/// Direction an element travels while entering.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    /// Unit vector of the travel (screen space, y grows downwards).
    pub fn vec(self) -> (f32, f32) {
        match self {
            Dir::Up => (0., -1.),
            Dir::Down => (0., 1.),
            Dir::Left => (-1., 0.),
            Dir::Right => (1., 0.),
        }
    }
}

/// Ease-out used by every enter (ease-out quint).
pub fn ease_enter(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(5)
}

/// Ease-in used by exits: starts slowly, leaves faster than it came.
pub fn ease_exit(t: f32) -> f32 {
    t.clamp(0., 1.).powi(3)
}

/// Ease-in-out used by things that move from one place to another (rows closing a gap).
pub fn ease_move(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (-2. * t + 2.).powi(3) / 2.
    }
}

/// Linear interpolation.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `elapsed / dur` clamped to 0..=1 (1 for a zero duration).
pub fn norm(elapsed: Duration, dur: Duration) -> f32 {
    if dur.is_zero() {
        return 1.;
    }
    (elapsed.as_secs_f32() / dur.as_secs_f32()).clamp(0., 1.)
}

/// What an enter transition does once reduced motion is taken into account.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan {
    /// Zero means "appear at the final state".
    pub dur: Duration,
    /// Travel in px, 0 when movement is removed.
    pub slide: f32,
}

/// Reduced motion removes movement and fades: the element appears at its final state.
pub fn plan(dur: Duration, slide: f32, reduced: bool) -> Plan {
    if reduced || dur.is_zero() {
        Plan {
            dur: Duration::ZERO,
            slide: 0.,
        }
    } else {
        Plan { dur, slide }
    }
}

/// Offset (dx, dy) in px of an element travelling `dir` by `px` at progress `p` (0 = start).
pub fn slide_offset(dir: Dir, px: f32, p: f32) -> (f32, f32) {
    let (vx, vy) = dir.vec();
    let rest = px * (1. - p.clamp(0., 1.));
    (-vx * rest, -vy * rest)
}

/// Alpha 0..=1 of a hover fill: `None` = pointer outside (instant removal), `Some(t)` = hovered
/// for `t` (eased over `FAST`). Reduced motion applies the fill at once.
pub fn hover_alpha(hovered_for: Option<Duration>, reduced: bool) -> f32 {
    match hovered_for {
        None => 0.,
        Some(_) if reduced => 1.,
        Some(t) => ease_enter(norm(t, FAST)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{BASE, SLOW};

    #[test]
    fn easings_hit_endpoints_and_are_monotonic() {
        for f in [ease_enter, ease_exit] {
            assert_eq!(f(0.), 0.);
            assert_eq!(f(1.), 1.);
            assert_eq!(f(2.), 1.);
            let mut last = 0.;
            for i in 0..=20 {
                let v = f(i as f32 / 20.);
                assert!(v >= last);
                last = v;
            }
        }
    }

    #[test]
    fn enter_is_fast_first_exit_is_slow_first() {
        assert!(ease_enter(0.3) > 0.3);
        assert!(ease_exit(0.3) < 0.3);
    }

    #[test]
    fn norm_clamps_and_handles_zero() {
        assert_eq!(norm(Duration::from_millis(80), BASE), 0.5);
        assert_eq!(norm(Duration::from_secs(1), SLOW), 1.);
        assert_eq!(norm(Duration::ZERO, Duration::ZERO), 1.);
    }

    #[test]
    fn reduced_motion_removes_movement() {
        assert_eq!(
            plan(BASE, 4., true),
            Plan {
                dur: Duration::ZERO,
                slide: 0.
            }
        );
        assert_eq!(plan(BASE, 4., false).slide, 4.);
        assert_eq!(plan(Duration::ZERO, 4., false).dur, Duration::ZERO);
    }

    #[test]
    fn slide_starts_opposite_to_travel_and_ends_at_rest() {
        assert_eq!(slide_offset(Dir::Down, 4., 0.), (0., -4.));
        assert_eq!(slide_offset(Dir::Up, 4., 0.), (0., 4.));
        assert_eq!(slide_offset(Dir::Left, 6., 0.), (6., 0.));
        assert_eq!(slide_offset(Dir::Right, 6., 1.), (0., 0.));
        assert_eq!(slide_offset(Dir::Down, 4., 0.5), (0., -2.));
    }

    #[test]
    fn hover_fill_fades_in_and_leaves_instantly() {
        assert_eq!(hover_alpha(None, false), 0.);
        assert_eq!(hover_alpha(Some(Duration::ZERO), false), 0.);
        let mid = hover_alpha(Some(FAST / 2), false);
        assert!(mid > 0.5 && mid < 1.);
        assert_eq!(hover_alpha(Some(FAST), false), 1.);
        assert_eq!(hover_alpha(Some(Duration::ZERO), true), 1.);
    }
}
