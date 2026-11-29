//! The remaining controls on real screens: the date picker's grid and days, progress, and toasts,
//! which stand still under the pointer.
//!
//! Depends on: `popover_tests` (scene boot), `menu_a11y_tests` (opening a popover).
use super::menu_a11y_tests::open;
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::go;
use crate::data::View;
use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, TestAppContext, point, px};
use std::time::Duration;
use ui::a11y::{Role, controls};
use web_time::Instant;

#[gpui::test]
fn the_date_picker_reads_a_month_of_named_days(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, _view, vcx) = open("detail due date picker", cx);
    let (grid, days) = vcx.update(|window, _| {
        let all = controls(window);
        let grid = all
            .iter()
            .find(|c| c.role() == Some(Role::Grid))
            .and_then(|c| c.label().map(str::to_string))
            .expect("a grid");
        let days = all
            .iter()
            .filter(|c| c.label().is_some_and(|l| l.ends_with(&grid)))
            .filter(|c| c.role() == Some(Role::Button))
            .count();
        (grid, days)
    });
    assert!((28..=31).contains(&days), "{grid}: {days} days");
    vcx.update(|window, _| {
        for name in ["Today", "Tomorrow", "Next week", "Previous month"] {
            ui::a11y::named(window, name);
        }
    });
}

#[gpui::test]
fn progress_is_read_as_progress(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Cycles);
    let bars = vcx.update(|window, _| {
        controls(window)
            .iter()
            .filter(|c| c.role() == Some(Role::ProgressIndicator))
            .count()
    });
    assert!(bars > 0);
}

#[gpui::test]
fn a_toast_is_a_status_that_waits_under_the_pointer(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let at = Instant::now();
    view.update(vcx, |t, cx| {
        t.toasts.push(("Saved the view".into(), at));
        cx.notify();
    });
    settle(&view, vcx, true);
    let toast = vcx.update(|window, _| ui::a11y::named(window, "Saved the view"));
    assert_eq!(toast.role(), Some(Role::Status));
    let age = |vcx: &mut gpui::VisualTestContext| view.read_with(vcx, |t, _| t.toast_clock.age(at));
    vcx.simulate_mouse_move(toast.bounds().center(), None, Modifiers::default());
    settle(&view, vcx, false);
    let held = age(vcx);
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(age(vcx), held, "held under the pointer");
    vcx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    settle(&view, vcx, false);
    std::thread::sleep(Duration::from_millis(60));
    assert!(age(vcx) > held, "ageing again");
}

#[gpui::test]
fn a_cycle_section_is_reached_and_folded_from_the_keyboard(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Cycles);
    let heading = |vcx: &mut gpui::VisualTestContext| {
        vcx.update(|window, _| {
            controls(window)
                .into_iter()
                // Which of Current, Upcoming and Past there are depends on today.
                .find(|c| c.role() == Some(Role::Button) && c.expanded().is_some())
                .expect("a section's heading")
        })
    };
    assert_eq!(heading(vcx).expanded(), Some(true));
    // Backwards from nowhere, the page's last stop comes first: the heading of its only section.
    // The heading is one of the first few stops of the page: try each from a fresh visit.
    let folded = (1..=12).find(|&stops| {
        go(&view, vcx, View::MyIssues);
        go(&view, vcx, View::Cycles);
        for _ in 0..stops {
            press(vcx, "tab");
        }
        press(vcx, "enter");
        settle(&view, vcx, true);
        let folded = view.read_with(vcx, |t, _| !t.proj.collapsed.is_empty());
        if !folded {
            press(vcx, "escape");
            settle(&view, vcx, true);
        }
        folded
    });
    assert!(
        folded.is_some(),
        "Tab reaches the heading and Enter folds it"
    );
    assert_eq!(heading(vcx).expanded(), Some(false));
    // The keyboard is still on it.
    press(vcx, "space");
    settle(&view, vcx, true);
    assert_eq!(heading(vcx).expanded(), Some(true), "space unfolds");
}

/// A key going down and up: a control activates when it is let go.
fn press(vcx: &mut gpui::VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).expect("a key");
    vcx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke });
}
