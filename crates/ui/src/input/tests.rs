//! Text input behaviour on GPUI's `TestAppContext`: typing, cursor movement, selection, clipboard, events.
use super::*;
use gpui::{
    ClipboardItem, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px,
};

type Events = Rc<RefCell<Vec<TextInputEvent>>>;

fn input(
    cx: &mut TestAppContext,
    multiline: bool,
) -> (Entity<TextInput>, &mut VisualTestContext, Events) {
    cx.update(crate::init);
    let (view, vcx) = cx.add_window_view(move |_, cx| TextInput::new(cx, "placeholder", multiline));
    let events: Events = Rc::default();
    let sink = events.clone();
    vcx.update(|window, cx| {
        let h = view.read(cx).focus_handle.clone();
        window.focus(&h, cx);
        cx.subscribe(&view, move |_, ev: &TextInputEvent, _| {
            sink.borrow_mut().push(ev.clone())
        })
        .detach();
    });
    (view, vcx, events)
}

fn text(v: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    v.read_with(cx, |t, _| t.text().to_string())
}
fn sel(v: &Entity<TextInput>, cx: &mut VisualTestContext) -> Range<usize> {
    v.read_with(cx, |t, _| t.selected_range.clone())
}

#[gpui::test]
fn typing_inserts_at_the_cursor(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("helo");
    c.simulate_keystrokes("left");
    c.simulate_input("l");
    assert_eq!(text(&v, c), "hello");
    assert_eq!(sel(&v, c), 4..4, "cursor sits after the inserted char");
}

#[gpui::test]
fn backspace_and_delete(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("abcd");
    c.simulate_keystrokes("backspace");
    assert_eq!(text(&v, c), "abc");
    c.simulate_keystrokes("left delete");
    assert_eq!(text(&v, c), "ab");
    c.simulate_keystrokes("home backspace");
    assert_eq!(text(&v, c), "ab", "backspace at the start is a no-op");
    c.simulate_keystrokes("end delete");
    assert_eq!(text(&v, c), "ab", "delete at the end is a no-op");
}

#[gpui::test]
fn graphemes_are_deleted_whole(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    // family emoji (ZWJ sequence) and a combining accent are one cursor stop each
    c.simulate_input("a\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}e\u{301}");
    c.simulate_keystrokes("backspace");
    assert_eq!(text(&v, c), "a\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
    c.simulate_keystrokes("backspace");
    assert_eq!(text(&v, c), "a");
}

#[gpui::test]
fn arrows_collapse_selection_to_its_edges(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("hello");
    c.simulate_keystrokes("shift-left shift-left");
    assert_eq!(sel(&v, c), 3..5);
    c.simulate_keystrokes("left");
    assert_eq!(sel(&v, c), 3..3);
    c.simulate_keystrokes("shift-right shift-right");
    c.simulate_keystrokes("right");
    assert_eq!(sel(&v, c), 5..5);
}

#[gpui::test]
fn select_all_then_type_replaces(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("old text");
    c.simulate_keystrokes("cmd-a");
    assert_eq!(sel(&v, c), 0..8);
    c.simulate_input("new");
    assert_eq!(text(&v, c), "new");
}

#[gpui::test]
fn word_and_line_motion(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("one two three");
    c.simulate_keystrokes("alt-left");
    assert_eq!(sel(&v, c), 8..8);
    c.simulate_keystrokes("alt-left");
    assert_eq!(sel(&v, c), 4..4);
    c.simulate_keystrokes("alt-right");
    assert_eq!(sel(&v, c), 7..7);
    c.simulate_keystrokes("home");
    assert_eq!(sel(&v, c), 0..0);
    c.simulate_keystrokes("end");
    assert_eq!(sel(&v, c), 13..13);
}

#[gpui::test]
fn enter_submits_single_line_but_breaks_multiline(cx: &mut TestAppContext) {
    let (v, c, ev) = input(cx, false);
    c.simulate_input("x");
    c.simulate_keystrokes("enter");
    assert_eq!(text(&v, c), "x");
    assert!(ev.borrow().contains(&TextInputEvent::Submit));
    c.simulate_keystrokes("shift-enter");
    assert_eq!(text(&v, c), "x", "no newline in a single-line input");

    let (v, c, ev) = input(cx, true);
    c.simulate_input("a");
    c.simulate_keystrokes("shift-enter");
    c.simulate_input("b");
    assert_eq!(text(&v, c), "a\nb");
    assert!(!ev.borrow().contains(&TextInputEvent::Submit));
    c.simulate_keystrokes("cmd-enter");
    assert!(
        ev.borrow().contains(&TextInputEvent::Submit),
        "cmd-enter submits"
    );
}

#[gpui::test]
fn escape_cancels(cx: &mut TestAppContext) {
    let (_, c, ev) = input(cx, false);
    c.simulate_keystrokes("escape");
    assert!(ev.borrow().contains(&TextInputEvent::Cancel));
}

#[gpui::test]
fn changed_event_reports_the_replaced_range(cx: &mut TestAppContext) {
    let (_, c, ev) = input(cx, false);
    c.simulate_input("abc");
    ev.borrow_mut().clear();
    c.simulate_keystrokes("left shift-left");
    c.simulate_input("X");
    assert_eq!(
        ev.borrow().as_slice(),
        &[TextInputEvent::Changed {
            replaced: 1..2,
            with: "X".into()
        }]
    );
}

#[gpui::test]
fn clipboard_cut_copy_paste(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("hello world");
    c.simulate_keystrokes("shift-left shift-left shift-left shift-left shift-left cmd-c");
    assert_eq!(
        c.read_from_clipboard().and_then(|i| i.text()).as_deref(),
        Some("world")
    );
    c.simulate_keystrokes("cmd-x");
    assert_eq!(text(&v, c), "hello ");
    c.simulate_keystrokes("home cmd-v");
    assert_eq!(text(&v, c), "worldhello ");
}

#[gpui::test]
fn a_secret_field_keeps_its_text_but_never_shows_or_copies_it(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    v.update(c, |t, _| t.secret = true);
    c.simulate_input("abc123");
    assert_eq!(text(&v, c), "abc123");
    v.read_with(c, |t, _| assert_eq!(t.shown().as_ref(), "******"));
    c.write_to_clipboard(ClipboardItem::new_string("before".into()));
    c.simulate_keystrokes("cmd-a cmd-c cmd-x");
    assert_eq!(text(&v, c), "abc123");
    let clip = c.read_from_clipboard().and_then(|i| i.text());
    assert_eq!(clip.as_deref(), Some("before"));
}

#[gpui::test]
fn paste_flattens_newlines_in_single_line(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.write_to_clipboard(ClipboardItem::new_string("a\nb".into()));
    c.simulate_keystrokes("cmd-v");
    assert_eq!(text(&v, c), "a b");
}

#[gpui::test]
fn set_text_puts_the_cursor_at_the_end_without_an_event(cx: &mut TestAppContext) {
    let (v, c, ev) = input(cx, false);
    v.update(c, |t, cx| t.set_text("préfix", cx));
    assert_eq!(sel(&v, c), 7..7, "byte offset after the two-byte é");
    assert!(ev.borrow().is_empty());
}

#[gpui::test]
fn plain_inputs_undo_and_redo_by_word(cx: &mut TestAppContext) {
    let (v, c, events) = input(cx, false);
    c.simulate_input("one two");
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), "one ");
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), "");
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), "", "nothing left to undo");
    c.simulate_keystrokes("cmd-shift-z cmd-shift-z cmd-shift-z");
    assert_eq!(text(&v, c), "one two");
    assert_eq!(sel(&v, c), 7..7);
    events.borrow_mut().clear();
    c.simulate_keystrokes("cmd-z");
    assert_eq!(
        events.borrow().as_slice(),
        [TextInputEvent::Changed {
            replaced: 4..7,
            with: String::new()
        }],
        "hosts hear about an undo"
    );
}

#[gpui::test]
fn undo_restores_erased_and_replaced_text(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, true);
    c.simulate_input("hello");
    c.simulate_keystrokes("backspace backspace");
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), "hello", "a run of backspaces is one step");
    assert_eq!(sel(&v, c), 5..5);
    c.simulate_keystrokes("cmd-a");
    c.simulate_input("bye");
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), "hello", "typing over a selection is one step");
    assert_eq!(sel(&v, c), 0..5);
    // A new edit drops the redo steps.
    c.simulate_keystrokes("right");
    c.simulate_input("!");
    c.simulate_keystrokes("cmd-shift-z");
    assert_eq!(text(&v, c), "hello!");
}

#[gpui::test]
fn replacing_the_text_programmatically_clears_the_history(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("draft");
    v.update(c, |t, cx| t.set_text("server", cx));
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), "server");
}

/// Click `times` in a row at the middle of the character starting at byte `at`.
fn click(v: &Entity<TextInput>, c: &mut VisualTestContext, at: usize, times: usize) {
    c.run_until_parked();
    let spot = v.read_with(c, |t, _| {
        let b = t.last_bounds.expect("painted");
        let from = t.position_for_index(at).expect("a caret");
        let to = t.position_for_index(at + 1).expect("a caret");
        point(
            b.left() + from.x + (to.x - from.x) * 0.25,
            b.top() + from.y + px(4.),
        )
    });
    c.simulate_event(gpui::MouseDownEvent {
        position: spot,
        button: MouseButton::Left,
        modifiers: Default::default(),
        click_count: times,
        first_mouse: false,
    });
}

#[gpui::test]
fn a_double_click_selects_the_word_and_a_triple_click_the_line(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("fix the crash");
    click(&v, c, 5, 2);
    assert_eq!(sel(&v, c), 4..7);
    click(&v, c, 5, 3);
    assert_eq!(sel(&v, c), 0..13);
    click(&v, c, 5, 1);
    assert!(sel(&v, c).is_empty(), "one click places the caret");
}

#[gpui::test]
fn dragging_after_a_double_click_adds_whole_words(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("fix the crash now");
    click(&v, c, 5, 2);
    let drag = |c: &mut VisualTestContext, at: usize| {
        let spot = v.read_with(c, |t, _| {
            let b = t.last_bounds.expect("painted");
            let p = t.position_for_index(at).expect("a caret");
            point(b.left() + p.x + px(1.), b.top() + p.y + px(4.))
        });
        c.simulate_mouse_move(spot, Some(MouseButton::Left), Default::default());
    };
    drag(c, 10);
    assert_eq!(sel(&v, c), 4..13, "forwards, to the end of that word");
    drag(c, 1);
    assert_eq!(sel(&v, c), 0..7, "backwards, keeping the first word");
}

#[gpui::test]
fn a_field_says_what_it_is_and_what_it_holds(cx: &mut TestAppContext) {
    use gpui_base::test_support::snapshots;
    let (v, c, _) = input(cx, false);
    c.simulate_input("hello");
    c.run_until_parked();
    let node = c.update(|window, _| {
        snapshots(window)
            .into_iter()
            .find(|s| s.role() == Some(gpui::Role::TextInput))
            .expect("a text field")
    });
    assert_eq!(node.label(), Some("placeholder"));
    assert_eq!(node.value(), Some("hello"));
    assert_eq!(node.focused(), Some(true));
    v.update(c, |t, cx| {
        t.name = Some("Title".into());
        cx.notify();
    });
    c.run_until_parked();
    c.update(|window, _| {
        assert!(snapshots(window).iter().any(|s| s.label() == Some("Title")));
    });
}

#[gpui::test]
fn option_and_command_delete_and_select_by_word_and_line(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, false);
    c.simulate_input("fix the crash now");
    c.simulate_keystrokes("alt-backspace");
    assert_eq!(text(&v, c), "fix the crash ");
    c.simulate_keystrokes("alt-shift-left");
    assert_eq!(sel(&v, c), 8..14);
    c.simulate_keystrokes("backspace home alt-delete");
    assert_eq!(text(&v, c), " the ");
    c.simulate_keystrokes("end cmd-shift-left");
    assert_eq!(sel(&v, c), 0..5);
    c.simulate_keystrokes("right cmd-backspace");
    assert_eq!(text(&v, c), "");
    c.simulate_keystrokes("cmd-z");
    assert_eq!(text(&v, c), " the ", "one step");
}

#[gpui::test]
fn command_delete_stays_on_its_line_and_arrows_reach_the_ends(cx: &mut TestAppContext) {
    let (v, c, _) = input(cx, true);
    c.simulate_input("one");
    c.simulate_keystrokes("enter");
    c.simulate_input("two words");
    c.simulate_keystrokes("cmd-backspace");
    assert_eq!(text(&v, c), "one\n");
    c.simulate_keystrokes("alt-backspace");
    assert_eq!(text(&v, c), "one", "at the start of a line, the break goes");
    c.simulate_keystrokes("cmd-up");
    assert_eq!(sel(&v, c), 0..0);
    c.simulate_keystrokes("cmd-shift-down");
    assert_eq!(sel(&v, c), 0..3);
}

#[gpui::test]
fn the_caret_blinks_and_stays_lit_while_it_moves(cx: &mut TestAppContext) {
    use crate::motion::CARET_BLINK;
    let (v, c, _) = input(cx, false);
    // Whatever this Mac is set to, this test is about the moving caret.
    let reduced = crate::motion::reduce_motion();
    c.simulate_input("ab");
    c.run_until_parked();
    let dark = |c: &mut VisualTestContext| v.read_with(c, |t, _| t.blink.dark);
    assert!(!dark(c));
    c.executor().advance_clock(CARET_BLINK);
    c.run_until_parked();
    assert_eq!(dark(c), !reduced, "half a cycle later");
    c.simulate_keystrokes("left");
    c.run_until_parked();
    assert!(!dark(c), "moving lights it");
}

#[gpui::test]
fn cmd_click_opens_web_mail_and_app_links_only(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (v, c) = cx.add_window_view(|_, cx| TextInput::new_rich(cx, "placeholder"));
    c.update(|window, cx| {
        let h = v.read(cx).focus_handle.clone();
        window.focus(&h, cx);
    });
    c.simulate_input("go there");
    c.run_until_parked();
    let at = v.read_with(c, |t, _| {
        let b = t.last_bounds.expect("painted");
        point(b.left() + px(4.), b.top() + t.line_height / 2.)
    });
    let mut click = |url: &str| {
        v.update(c, |t, cx| {
            let attrs = model::richtext::Attrs {
                link: Some(url.into()),
                ..Default::default()
            };
            t.runs = vec![Run { range: 0..8, attrs }];
            cx.notify();
        });
        c.run_until_parked();
        c.simulate_mouse_down(at, MouseButton::Left, Modifiers::command());
        c.simulate_mouse_up(at, MouseButton::Left, Modifiers::command());
        c.opened_url()
    };
    // Refused ones first: the context keeps the last address it was asked to open.
    for url in [
        "file:///Applications/Calculator.app",
        "smb://host/share",
        "vscode://x",
        "javascript:alert(1)",
        "/etc/hosts",
        "no scheme",
    ] {
        assert_eq!(click(url), None, "{url}");
    }
    for url in [
        "https://example.com/a",
        "HTTP://example.com",
        "mailto:someone@example.com",
        "tracklet://issue/ENG-1",
    ] {
        assert_eq!(click(url).as_deref(), Some(url), "{url}");
    }
}
