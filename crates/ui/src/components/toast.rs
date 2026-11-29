//! Toast card: slides in from the right, holds, fades and slides out during its last `EXIT_BASE`.
//! Props: key (unique per toast), message, optional action (`ToastAction`: label + handler), age
//! (the caller removes it at `motion::TOAST_TTL`, and may hold the age still), `since`: the age
//! at which its clock last started (zero unless it was held).
//! Assistive technology reads a status with the message and a named button; the caller says it
//! aloud with `ui::announce`.
//! States: entering (fade + slide at `base`), shown, auto-dismissing (fade at `EXIT_BASE`);
//! reduced motion: plain card. Action: rest, hover (underline), pressed (dim), keyboard-focus
//! ring; tab stop (the toast never takes focus by itself).
//! Entry points: `toast_card`, `toast_phase`.
use super::focus::FocusExt as _;
use crate::motion::{self, EXIT_BASE, TOAST_TTL};
use crate::theme::*;
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, ElementId, FontWeight, Role,
    SharedString, Window, div, px,
};
use gpui_base::TestSupportExt as _;
use std::time::Duration;

/// Horizontal travel of the slide-in.
const SLIDE_PX: f32 = 24.;
/// Horizontal travel of the exit.
const LEAVE_PX: f32 = 8.;

/// The button of a toast, such as "Undo".
pub struct ToastAction {
    label: SharedString,
    on_click: ToastHandler,
}

type ToastHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl ToastAction {
    /// A button labelled `label` running `on_click`.
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Box::new(on_click),
        }
    }
}

/// Opacity and horizontal offset (px, positive = to the right) of a toast of `age`.
pub fn toast_phase(age: Duration, reduced: bool) -> (f32, f32) {
    if reduced {
        return (1., 0.);
    }
    let p = motion::ease_enter(motion::norm(age, motion::BASE));
    let q = motion::ease_exit(motion::norm(
        age.saturating_sub(TOAST_TTL.saturating_sub(EXIT_BASE)),
        EXIT_BASE,
    ));
    (p * (1. - q), SLIDE_PX * (1. - p) + LEAVE_PX * q)
}

/// One toast; render it from the toast stack with the age of its entry. `key` tells the toasts of
/// the stack apart. Frames are requested while it moves (enter, exit) and at a low rate while it
/// holds.
pub fn toast_card(
    key: usize,
    msg: impl Into<SharedString>,
    action: Option<ToastAction>,
    age: Duration,
    since: Duration,
    cx: &App,
) -> AnyElement {
    let msg: SharedString = msg.into();
    let t = theme(cx);
    let (alpha, slide) = toast_phase(age, motion::reduce_motion());
    let hold = TOAST_TTL.saturating_sub(motion::BASE + EXIT_BASE);
    let button = action.map(|a| {
        div()
            .id(("toast-action", key))
            .role(Role::Button)
            .aria_label(a.label.clone())
            .px(px(4.))
            .rounded(t.radii.sm)
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .font_weight(FontWeight(500.))
            .text_color(t.colors.accent)
            .hover(|s| s.underline())
            .active(motion::pressed_scale)
            .relative()
            .tab_stop_ring_rounded(t.radii.sm, cx)
            .when(crate::probes_enabled(), |d| {
                d.child(crate::probe("toast-undo".to_string()))
            })
            .on_click(a.on_click)
            .child(a.label)
    });
    // The frames still to come: enter, hold and exit, or what is left of them after a hold.
    let leave = TOAST_TTL.saturating_sub(EXIT_BASE);
    let runs = if since.is_zero() {
        vec![
            Animation::new(motion::BASE),
            Animation::new(hold).with_max_fps(4.),
            Animation::new(EXIT_BASE),
        ]
    } else {
        vec![
            Animation::new(leave.saturating_sub(since).max(motion::FRAME)).with_max_fps(4.),
            Animation::new(EXIT_BASE),
        ]
    };
    let tick =
        ElementId::NamedInteger(format!("toast-tick-{key}").into(), since.as_millis() as u64);
    div()
        .id(("toast", key))
        .role(Role::Status)
        .aria_label(msg.clone())
        .px(px(12.))
        .py(px(6.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(t.radii.lg)
        .bg(t.colors.raised)
        .border_1()
        .border_color(t.colors.border)
        .shadow_lg()
        .text_size(t.text.small)
        .text_color(t.colors.text)
        .opacity(alpha)
        .ml(px(slide))
        .child(msg)
        .children(button)
        .test_support()
        .with_animations(
            tick,
            runs,
            // The values come from `age` (re-rendered every frame the animation requests).
            |el, _, _| el,
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enters_from_the_right_then_holds() {
        let (a0, s0) = toast_phase(Duration::ZERO, false);
        assert_eq!((a0, s0), (0., SLIDE_PX));
        let (a, s) = toast_phase(motion::BASE, false);
        assert_eq!((a, s), (1., 0.));
        assert_eq!(toast_phase(Duration::from_secs(2), false), (1., 0.));
    }

    #[test]
    fn fades_out_over_the_last_exit_window() {
        let start = TOAST_TTL - EXIT_BASE;
        assert_eq!(toast_phase(start, false).0, 1.);
        let mid = toast_phase(start + EXIT_BASE / 2, false).0;
        assert!(mid > 0. && mid < 1.);
        assert_eq!(toast_phase(TOAST_TTL, false).0, 0.);
    }

    #[test]
    fn reduced_motion_is_a_plain_card() {
        assert_eq!(toast_phase(Duration::ZERO, true), (1., 0.));
    }
}
