//! Reading text on real screens: dragging across the lines of a comment selects them, Cmd-C
//! copies them one per line, and a click elsewhere lets go.
//!
//! Depends on: `popover_tests` (scene boot), a comment added to the first issue.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::Tracklet;
use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

const BODY: &str = "first line of the note\nand the second one";

fn clipboard(vcx: &mut VisualTestContext) -> Option<String> {
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
}

fn drag(
    view: &Entity<Tracklet>,
    vcx: &mut VisualTestContext,
    from: Point<Pixels>,
    to: Point<Pixels>,
) {
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
}

#[gpui::test]
fn a_drag_across_a_comment_copies_its_lines(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let issue = view.read_with(vcx, |t, _| *t.query.ids().first().expect("an issue"));
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    settle(&view, vcx, false);
    ui::force_probes();
    view.update_in(vcx, |t, window, cx| {
        let input = t.detail.as_ref().expect("the issue").comment.clone();
        input.update(cx, |i, cx| i.focus(window, cx));
    });
    settle(&view, vcx, false);
    let (first, second) = BODY.split_once('\n').expect("two lines");
    vcx.simulate_input(first);
    vcx.simulate_keystrokes("enter");
    vcx.simulate_input(second);
    vcx.simulate_keystrokes("cmd-enter");
    // The keyboard leaves the composer, as after a click on the page.
    view.update_in(vcx, |t, window, cx| window.focus(&t.focus, cx));
    settle(&view, vcx, false);
    view.update(vcx, |t, cx| {
        t.detail
            .as_ref()
            .expect("the issue")
            .scroll
            .scroll_to_bottom();
        cx.notify();
    });
    settle(&view, vcx, false);
    settle(&view, vcx, false);
    let line = |vcx: &mut VisualTestContext, text: &str| {
        vcx.update(|_, cx| ui::bounds_of(cx, &format!("read:{text}")))
            .unwrap_or_else(|| panic!("{text:?} is not shown"))
    };
    let first = line(vcx, "first line of the note");
    let second = line(vcx, "and the second one");
    let from = point(first.left() + px(1.), first.center().y);
    let to = point(second.right() - px(1.), second.center().y);
    drag(&view, vcx, from, to);
    vcx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(vcx).as_deref(), Some(BODY));

    // A double click takes the word.
    vcx.simulate_event(gpui::MouseDownEvent {
        position: from,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    vcx.simulate_mouse_up(from, MouseButton::Left, Modifiers::default());
    settle(&view, vcx, false);
    vcx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(vcx).as_deref(), Some("first"));

    // The composer keeps the keyboard while the page is selected: Cmd-C still copies it.
    view.update_in(vcx, |t, window, cx| {
        let input = t.detail.as_ref().expect("the issue").comment.clone();
        input.update(cx, |i, cx| i.focus(window, cx));
    });
    settle(&view, vcx, false);
    drag(&view, vcx, from, to);
    vcx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(vcx).as_deref(), Some(BODY));

    // A click elsewhere lets go: the next copy leaves the clipboard alone.
    vcx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("kept".into())));
    vcx.simulate_click(point(px(2.), px(2.)), Modifiers::default());
    settle(&view, vcx, false);
    vcx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(vcx).as_deref(), Some("kept"));
}
