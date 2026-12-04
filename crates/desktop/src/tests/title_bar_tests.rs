//! The strip that replaced the system title bar: its empty parts move the window, its controls do
//! not, full screen gives the window buttons' room back, and search and new issue come to it when
//! the sidebar is hidden.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go};
use crate::app::Tracklet;
use crate::data::View;
use gpui::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    point, px,
};
use ui::metrics::{LIGHTS_W, TITLE_BAR_H};

const WIN: (f32, f32) = (1440., 900.);

type Vcx = VisualTestContext;

fn bounds(vcx: &mut Vcx, name: &str) -> Option<Bounds<Pixels>> {
    vcx.update(|_, cx| ui::bounds_of(cx, name))
}

fn moves(vcx: &mut Vcx) -> usize {
    vcx.update(|_, cx| ui::window_moves(cx))
}

/// Press at `from`, drag a little and let go.
fn drag(view: &Entity<Tracklet>, vcx: &mut Vcx, from: Point<Pixels>) {
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    let to = from + point(px(6.), px(2.));
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
}

#[gpui::test]
fn the_empty_strip_moves_the_window_and_its_buttons_do_not(cx: &mut TestAppContext) {
    let _g = serial();
    // The toggle below hides the sidebar over `motion::SLOW` of wall-clock time. Where the strip
    // keeps no room for the window buttons (off macOS, as in CI), the back button slides left
    // with it, and the press redraws the window: the button left the pointer before the release,
    // so the click was lost or not, depending on timing (TRK-199). Without motion the sidebar is
    // hidden at once and the button stays put.
    ui::motion::force_reduce_motion();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    go(&view, vcx, View::Projects);
    assert_eq!(moves(vcx), 0);

    // Far from every control.
    drag(&view, vcx, point(px(900.), px(TITLE_BAR_H / 2.)));
    assert_eq!(moves(vcx), 1);
    // Above a button, still on the strip.
    drag(&view, vcx, point(px(900.), px(3.)));
    assert_eq!(moves(vcx), 2);

    // A press on a control stays with the control, even if the pointer wanders: it moves
    // nothing, and the control is still clicked.
    for name in ["sidebar-toggle", "nav-back"] {
        let at = bounds(vcx, name).expect(name).center();
        drag(&view, vcx, at);
        assert_eq!(moves(vcx), 2, "{name}");
    }
    view.read_with(vcx, |t, _| {
        assert!(t.nav.sidebar_collapsed);
        assert_eq!(t.view, View::Inbox);
    });
    // Moving with the button held from the page does not catch the strip.
    vcx.simulate_mouse_down(
        point(px(900.), px(500.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    vcx.simulate_mouse_move(
        point(px(900.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    vcx.simulate_mouse_up(
        point(px(900.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(moves(vcx), 2);
}

#[gpui::test]
fn the_buttons_keep_clear_of_the_window_buttons_except_in_full_screen(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    let left = |vcx: &mut Vcx| {
        let b = bounds(vcx, "sidebar-toggle").expect("the toggle");
        assert!(
            f32::from(b.bottom()) <= TITLE_BAR_H,
            "{b:?} is in the strip"
        );
        f32::from(b.left())
    };
    let windowed = left(vcx);
    if cfg!(target_os = "macos") {
        assert!(
            windowed >= LIGHTS_W,
            "{windowed} leaves room for the lights"
        );
    }
    vcx.update(|window, _| window.toggle_fullscreen());
    settle(&view, vcx, false);
    let full = left(vcx);
    assert!(
        full < 20.,
        "{full}: nothing to keep clear of in full screen"
    );
}

#[gpui::test]
fn a_hidden_sidebar_leaves_search_and_new_issue_in_the_strip(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    assert!(bounds(vcx, "bar-search").is_none());
    click(&view, vcx, "sidebar-toggle");
    // The sidebar slides out over a moment.
    for _ in 0..3 {
        std::thread::sleep(ui::motion::SLOW);
        view.update(vcx, |_, cx| cx.notify());
        settle(&view, vcx, false);
    }
    click(&view, vcx, "bar-search");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Search));
    click(&view, vcx, "bar-new-issue");
    view.read_with(vcx, |t, _| assert!(t.create.is_some()));
}
