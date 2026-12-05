//! The editor's `/` and `@` menus in the issue description and the comment composer at three
//! window sizes: inside the window, never over the caret line, keyboard cursor scrolled into view,
//! typing keeps filtering, Esc and outside clicks close it while the editor keeps focus.
//!
//! Depends on: `popover_tests` (scene boot at a window size), harness fixture `default`.
use super::popover_tests::{boot_scene, inside, serial, settle};
use crate::app::*;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use ui::TextInput;

const SIZES: [(f32, f32); 3] = [(960., 600.), (1280., 800.), (2560., 1440.)];

type Vcx = VisualTestContext;
type Pick = fn(&Detail) -> Entity<TextInput>;

const HOSTS: [(&str, Pick); 2] = [
    ("description", |d| d.desc.clone()),
    ("comment composer", |d| d.comment.clone()),
];

fn open_editor(view: &Entity<Tracklet>, vcx: &mut Vcx, pick: Pick) -> Entity<TextInput> {
    view.update_in(vcx, |t, w, cx| {
        let id = *t.query.ids().first().expect("fixture issue");
        t.open_detail(id, w, cx);
    });
    settle(view, vcx, false);
    let input = view.read_with(vcx, |t, _| pick(t.detail.as_ref().expect("detail open")));
    view.update_in(vcx, |_, w, cx| crate::app::focus_input(&input, w, cx));
    settle(view, vcx, false);
    vcx.simulate_keystrokes("cmd-a backspace");
    settle(view, vcx, false);
    input
}

fn focused(input: &Entity<TextInput>, vcx: &mut Vcx) -> bool {
    vcx.update(|window, cx| input.read(cx).is_focused(window))
}

fn status(input: &Entity<TextInput>, vcx: &mut Vcx) -> Option<(usize, usize, bool)> {
    input.read_with(vcx, |i, _| i.menu_status())
}

fn assert_placed(
    ctx: &str,
    view: &Entity<Tracklet>,
    input: &Entity<TextInput>,
    vcx: &mut Vcx,
    win: (f32, f32),
) {
    settle(view, vcx, true);
    let pop = vcx
        .update(|_, cx| ui::popover_bounds_of(cx, "rich-menu"))
        .unwrap_or_else(|| panic!("{ctx}: menu not painted"));
    let caret = input
        .read_with(vcx, |i, _| i.caret_bounds())
        .expect("caret painted");
    assert!(inside(pop, win), "{ctx}: menu {pop:?} leaves the window");
    // Above or below the caret line, never over it (when the line itself is on screen).
    if f32::from(caret.top()) >= 0. && f32::from(caret.bottom()) <= win.1 {
        assert!(
            pop.bottom() <= caret.top() + px(1.5) || pop.top() >= caret.bottom() - px(1.5),
            "{ctx}: menu {pop:?} covers the caret line {caret:?}"
        );
    }
}

fn walk_menu(ctx: &str, view: &Entity<Tracklet>, input: &Entity<TextInput>, vcx: &mut Vcx) {
    let (_, n, _) = status(input, vcx).expect("menu open");
    for step in 1..=n + 1 {
        vcx.simulate_keystrokes("down");
        settle(view, vcx, false);
        let (sel, _, shown) = status(input, vcx).expect("menu open");
        assert_eq!(sel, step % n, "{ctx}: cursor");
        assert!(shown, "{ctx}: row {sel} of {n} is scrolled out of view");
    }
    vcx.simulate_keystrokes("up up");
    settle(view, vcx, false);
    let (sel, _, shown) = status(input, vcx).expect("menu open");
    assert_eq!(sel, n - 1, "{ctx}: Up wraps");
    assert!(shown, "{ctx}: last row hidden after wrapping up");
}

/// One window size per test, so the sizes run side by side.
fn run(trigger: &str, win: (f32, f32), cx: &mut TestAppContext) {
    let _g = serial();
    {
        for (name, pick) in HOSTS {
            let ctx = format!("{name} `{trigger}` at {}x{}", win.0, win.1);
            let (_fx, view, vcx) = boot_scene(cx, win);
            let input = open_editor(&view, vcx, pick);
            // At the top of the editor, then with the caret pushed far down.
            for lines in [0, 14] {
                vcx.simulate_keystrokes("cmd-a backspace");
                for _ in 0..lines {
                    vcx.simulate_keystrokes("shift-enter");
                }
                settle(&view, vcx, false);
                vcx.update(|_, cx| ui::clear_popover_bounds(cx));
                vcx.simulate_input(trigger);
                assert_placed(&ctx, &view, &input, vcx, win);
                assert!(focused(&input, vcx), "{ctx}: editor lost focus");
                walk_menu(&ctx, &view, &input, vcx);
            }
        }
    }
}

#[gpui::test]
fn slash_menu_stays_in_the_window_and_follows_the_cursor_small(cx: &mut TestAppContext) {
    run("/", SIZES[0], cx);
}

#[gpui::test]
fn slash_menu_stays_in_the_window_and_follows_the_cursor_medium(cx: &mut TestAppContext) {
    run("/", SIZES[1], cx);
}

#[gpui::test]
fn slash_menu_stays_in_the_window_and_follows_the_cursor_large(cx: &mut TestAppContext) {
    run("/", SIZES[2], cx);
}

#[gpui::test]
fn mention_menu_stays_in_the_window_and_follows_the_cursor_small(cx: &mut TestAppContext) {
    run("@", SIZES[0], cx);
}

#[gpui::test]
fn mention_menu_stays_in_the_window_and_follows_the_cursor_medium(cx: &mut TestAppContext) {
    run("@", SIZES[1], cx);
}

#[gpui::test]
fn mention_menu_stays_in_the_window_and_follows_the_cursor_large(cx: &mut TestAppContext) {
    run("@", SIZES[2], cx);
}

#[gpui::test]
fn typing_filters_and_esc_or_outside_click_close_with_the_editor_focused(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, SIZES[0]);
    for (name, pick) in HOSTS {
        let input = open_editor(&view, vcx, pick);
        vcx.simulate_input("/");
        settle(&view, vcx, false);
        let all = status(&input, vcx).expect("slash menu").1;
        vcx.simulate_input("head");
        settle(&view, vcx, false);
        let (_, n, shown) = status(&input, vcx).expect("still open while filtering");
        assert!(n < all && shown, "{name}: filtered to {n} of {all}");
        vcx.simulate_keystrokes("escape");
        settle(&view, vcx, false);
        assert_eq!(status(&input, vcx), None, "{name}: Esc closes");
        assert!(focused(&input, vcx), "{name}: Esc keeps the editor focused");
        input.read_with(vcx, |i, _| assert_eq!(i.text(), "/head"));

        vcx.simulate_keystrokes("cmd-a backspace");
        vcx.simulate_input("@");
        settle(&view, vcx, true);
        assert!(status(&input, vcx).is_some());
        vcx.simulate_click(point(px(2.), px(2.)), Modifiers::default());
        settle(&view, vcx, false);
        assert_eq!(status(&input, vcx), None, "{name}: outside click closes");
        assert!(focused(&input, vcx), "{name}: and keeps focus");
        vcx.simulate_input("x");
        input.read_with(vcx, |i, _| assert_eq!(i.text(), "@x"));

        // Enter applies the highlighted row.
        vcx.simulate_keystrokes("cmd-a backspace");
        vcx.simulate_input("@gra");
        settle(&view, vcx, false);
        vcx.simulate_keystrokes("enter");
        settle(&view, vcx, false);
        input.read_with(vcx, |i, _| {
            assert!(i.text().starts_with("@Grace"), "{name}: {}", i.text())
        });
        assert!(focused(&input, vcx));
    }
}
