//! Keyboard focus flows on GPUI's `TestAppContext`: Tab order through component tab stops, focus
//! trap cycling, arrow-key roving, input modality switching.
use super::*;
use crate::modality;
use gpui::{Context, IntoElement, Render, div, prelude::*};
use gpui::{FocusHandle, TestAppContext, VisualTestContext, Window};

struct Demo {
    handles: Vec<FocusHandle>,
}

impl Demo {
    fn new(cx: &mut Context<Self>) -> Self {
        Demo {
            handles: (0..4).map(|_| cx.focus_handle().tab_stop(true)).collect(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let h = self.handles.clone();
        let _ = window;
        div()
            .child(button("outside", "Outside", BtnKind::Ghost, false, cx).track_focus(&h[0]))
            .child(focus_trap(
                div()
                    .child(button("a", "A", BtnKind::Ghost, false, cx).track_focus(&h[1]))
                    .child(button("b", "B", BtnKind::Ghost, false, cx).track_focus(&h[2])),
                "test-trap",
                cx,
            ))
            .child(button("after", "After", BtnKind::Ghost, false, cx).track_focus(&h[3]))
    }
}

fn demo(cx: &mut TestAppContext) -> (gpui::Entity<Demo>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.add_window_view(|_, cx| Demo::new(cx))
}

fn focused(v: &gpui::Entity<Demo>, c: &mut VisualTestContext) -> Option<usize> {
    let hs = v.read_with(c, |d, _| d.handles.clone());
    c.update(|window, _| hs.iter().position(|h| h.is_focused(window)))
}

#[gpui::test]
fn tab_walks_the_tab_stops_in_order(cx: &mut TestAppContext) {
    let (v, c) = demo(cx);
    let h0 = v.read_with(c, |d, _| d.handles[0].clone());
    c.update(|window, cx| window.focus(&h0, cx));
    assert_eq!(focused(&v, c), Some(0));
    c.simulate_keystrokes("tab");
    assert_eq!(focused(&v, c), Some(1));
    let h3 = v.read_with(c, |d, _| d.handles[3].clone());
    c.update(|window, cx| window.focus(&h3, cx));
    c.simulate_keystrokes("shift-tab");
    assert_eq!(focused(&v, c), Some(2));
}

#[gpui::test]
fn trap_keeps_tab_inside_and_wraps(cx: &mut TestAppContext) {
    let (v, c) = demo(cx);
    let h1 = v.read_with(c, |d, _| d.handles[1].clone());
    c.update(|window, cx| window.focus(&h1, cx));
    c.simulate_keystrokes("tab");
    assert_eq!(focused(&v, c), Some(2));
    c.simulate_keystrokes("tab");
    assert_eq!(
        focused(&v, c),
        Some(1),
        "wraps to the first stop inside the trap"
    );
    c.simulate_keystrokes("shift-tab");
    assert_eq!(focused(&v, c), Some(2), "reverse wraps to the last stop");
}

#[gpui::test]
fn key_press_switches_modality_to_keyboard(cx: &mut TestAppContext) {
    let (v, c) = demo(cx);
    let h0 = v.read_with(c, |d, _| d.handles[0].clone());
    c.update(|window, cx| window.focus(&h0, cx));
    modality::note_pointer(500., 500.);
    assert!(!modality::is_keyboard());
    c.simulate_keystrokes("tab");
    assert!(modality::is_keyboard());
    assert!(modality::note_pointer(10., 10.));
    assert!(!modality::is_keyboard());
}
