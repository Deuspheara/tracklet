//! The parts of a window that stand where the system title bar stood: dragging them moves the
//! window, a double click does what the system does for a title bar, and offscreen pictures show
//! stand-ins for the window buttons.
//! Props: any element; mark the controls inside the area with [`window_drag_blocker`].
//! States: rest; armed (button held on an empty part, not moved yet).
//! Entry points: `window_drag_area`, `window_drag_blocker`, `move_windows_for_real`,
//! `window_moves`, `show_stand_in_lights`, `stand_in_lights`.
//!
//! Only a window opened for a person is moved ([`move_windows_for_real`]): the test platform
//! cannot move one, so elsewhere a drag is only counted.
use crate::theme::{metrics, theme};
use gpui::prelude::*;
use gpui::{App, Div, Global, MouseButton, div, px};

#[derive(Default)]
struct WindowDrag {
    real: bool,
    armed: bool,
    /// The press under way landed on a control inside a drag area.
    blocked: bool,
    moves: usize,
    stand_in: bool,
}

impl Global for WindowDrag {}

/// Let drags move the window (the app's own window only).
pub fn move_windows_for_real(cx: &mut App) {
    cx.default_global::<WindowDrag>().real = true;
}

/// How many drags have asked for the window to move.
pub fn window_moves(cx: &App) -> usize {
    cx.try_global::<WindowDrag>().map_or(0, |d| d.moves)
}

/// Paint the stand-in window buttons: offscreen windows have none of their own.
pub fn show_stand_in_lights(cx: &mut App) {
    cx.default_global::<WindowDrag>().stand_in = true;
}

/// The three stand-in window buttons, placed as the real ones are; `None` in a real window. The
/// parent must be `relative` and start at the top left of the window.
pub fn stand_in_lights(cx: &App) -> Option<Div> {
    if !cx.try_global::<WindowDrag>().is_some_and(|d| d.stand_in) {
        return None;
    }
    let c = theme(cx).colors;
    Some(
        div()
            .absolute()
            .left(px(metrics::LIGHTS_X))
            .top(px(metrics::LIGHTS_Y))
            .flex()
            .gap(px(9.))
            .children(
                [c.danger, c.status_progress, c.ok]
                    .map(|color| div().size(px(14.)).rounded_full().bg(color)),
            ),
    )
}

/// Make the empty parts of `area` work as a title bar.
pub fn window_drag_area<E: InteractiveElement>(area: E) -> E {
    area.on_mouse_down(MouseButton::Left, |e, window, cx| {
        let drag = cx.default_global::<WindowDrag>();
        // Children hear the press first: a control has already claimed it.
        let blocked = std::mem::take(&mut drag.blocked);
        drag.armed = !blocked && e.click_count == 1;
        if !blocked && e.click_count == 2 {
            window.titlebar_double_click();
        }
    })
    .on_mouse_move(|e, window, cx| {
        if e.pressed_button != Some(MouseButton::Left)
            || !cx.try_global::<WindowDrag>().is_some_and(|d| d.armed)
        {
            return;
        }
        let drag = cx.default_global::<WindowDrag>();
        drag.armed = false;
        drag.moves += 1;
        if drag.real {
            window.start_window_move();
        }
    })
    .on_mouse_up(MouseButton::Left, |_, _, cx| disarm(cx))
    .on_mouse_up_out(MouseButton::Left, |_, _, cx| disarm(cx))
}

/// Keep presses on `control` from moving the window it sits on.
pub fn window_drag_blocker<E: InteractiveElement>(control: E) -> E {
    control.on_mouse_down(MouseButton::Left, |_, _, cx| {
        cx.default_global::<WindowDrag>().blocked = true;
    })
}

fn disarm(cx: &mut App) {
    if cx.try_global::<WindowDrag>().is_some_and(|d| d.armed) {
        cx.default_global::<WindowDrag>().armed = false;
    }
}
