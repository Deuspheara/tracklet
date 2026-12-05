//! Menus and lists on real screens as assistive technology sees them: every popover is read as a
//! menu, a list or a dialog with a name, every row in it is named, and rows say when they are on
//! or disabled.
//!
//! Depends on: `popover_tests` (the table of every popover, scene boot).
use super::popover_tests::{CASES, boot_scene, serial, settle};
use crate::app::Tracklet;
use crate::screens::filters::Sub;
use gpui::{Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point, px};
use ui::a11y::{ElementSnapshot, Role, controls};

fn is_container(r: Role) -> bool {
    matches!(r, Role::Menu | Role::ListBox | Role::Dialog)
}

fn is_row(r: Role) -> bool {
    matches!(
        r,
        Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio | Role::ListBoxOption
    )
}

fn of(vcx: &mut VisualTestContext, keep: fn(Role) -> bool) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| {
        controls(window)
            .into_iter()
            .filter(|c| c.role().is_some_and(keep))
            .collect()
    })
}

/// Open the popover `name` of the popover table in a fresh window.
pub(super) fn open<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (
    crate::harness::fixtures::Fixture,
    Entity<Tracklet>,
    &'a mut VisualTestContext,
) {
    let c = CASES.iter().find(|c| c.name == name).expect("a case");
    let (fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, w, cx| (c.setup)(t, w, cx));
    settle(&view, vcx, false);
    view.update_in(vcx, |t, w, cx| (c.open)(t, w, cx));
    settle(&view, vcx, true);
    (fx, view, vcx)
}

/// Popovers that hold no list of choices: a calendar's days are not observed yet.
const NO_ROWS: [&str; 3] = [
    "detail due date picker",
    "list due date picker",
    "display popover",
];

/// Every third popover from `part` on; three tests, so the parts run side by side.
fn popovers_are_named(cx: &mut TestAppContext, part: usize) {
    let _g = serial();
    let mut wrong = vec![];
    for c in CASES.iter().skip(part).step_by(3) {
        let (_fx, _view, vcx) = open(c.name, cx);
        let containers = of(vcx, is_container);
        let rows = of(vcx, is_row);
        if containers.is_empty() && !NO_ROWS.contains(&c.name) {
            wrong.push(format!("{}: no menu, list or dialog", c.name));
        }
        if rows.is_empty() && !NO_ROWS.contains(&c.name) {
            wrong.push(format!("{}: no rows", c.name));
        }
        for e in containers.iter().chain(&rows) {
            if e.label().is_none_or(str::is_empty) {
                wrong.push(format!("{}: unnamed {:?} {:?}", c.name, e.role(), e.path()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[gpui::test]
fn every_popover_is_a_named_menu_or_list_with_named_rows_1(cx: &mut TestAppContext) {
    popovers_are_named(cx, 0);
}

#[gpui::test]
fn every_popover_is_a_named_menu_or_list_with_named_rows_2(cx: &mut TestAppContext) {
    popovers_are_named(cx, 1);
}

#[gpui::test]
fn every_popover_is_a_named_menu_or_list_with_named_rows_3(cx: &mut TestAppContext) {
    popovers_are_named(cx, 2);
}

/// `(name, role, checked)` of the rows showing.
fn rows(vcx: &mut VisualTestContext) -> Vec<(String, Role, Option<bool>)> {
    of(vcx, is_row)
        .iter()
        .map(|r| {
            (
                r.label().unwrap_or_default().to_string(),
                r.role().expect("a role"),
                r.checked(),
            )
        })
        .collect()
}

#[gpui::test]
fn a_chosen_row_is_a_checked_radio_button(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, _view, vcx) = open("projects zoom menu", cx);
    let rows = rows(vcx);
    assert!(rows.len() == 4, "{rows:?}");
    assert!(rows.iter().all(|r| r.1 == Role::MenuItemRadio), "{rows:?}");
    let on = rows.iter().filter(|r| r.2 == Some(true)).count();
    assert_eq!(on, 1, "{rows:?}");
}

#[gpui::test]
fn a_toggle_row_is_a_check_box_that_reports_the_keyboard(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = open("projects filter menu", cx);
    let archived = |vcx: &mut VisualTestContext| {
        rows(vcx)
            .into_iter()
            .find(|r| r.0 == "Show archived")
            .expect("the row")
    };
    // The menu is longer than its panel: the last row scrolls in with the cursor.
    vcx.simulate_keystrokes("end");
    settle(&view, vcx, false);
    let before = archived(vcx);
    assert_eq!(before.1, Role::MenuItemCheckBox);
    vcx.simulate_keystrokes("enter");
    settle(&view, vcx, false);
    assert_eq!(archived(vcx).2, before.2.map(|on| !on));
}

#[gpui::test]
fn a_row_that_cannot_be_used_says_so(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    super::sidebar_click_tests::go(&view, vcx, crate::data::View::Board(team));
    let more = vcx
        .update(|_, cx| ui::bounds_of(cx, "col-more-0"))
        .expect("a column menu button");
    vcx.simulate_click(more.center(), Modifiers::default());
    settle(&view, vcx, true);
    let disabled: Vec<_> = of(vcx, is_row)
        .iter()
        .map(|r| (r.label().unwrap_or_default().to_string(), r.disabled()))
        .collect();
    assert!(
        disabled.contains(&("Show all columns".into(), Some(true))),
        "{disabled:?}"
    );
    assert!(disabled.iter().any(|r| r.1 != Some(true)), "{disabled:?}");
}

#[gpui::test]
fn the_picker_list_marks_the_row_under_the_cursor(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = open("list status picker", cx);
    let cursor = |vcx: &mut VisualTestContext| {
        let marked: Vec<_> = of(vcx, is_row)
            .into_iter()
            .filter(|r| r.selected() == Some(true))
            .filter_map(|r| r.label().map(str::to_string))
            .collect();
        assert_eq!(marked.len(), 1, "{marked:?}");
        marked[0].clone()
    };
    let first = cursor(vcx);
    vcx.simulate_keystrokes("down");
    settle(&view, vcx, false);
    assert_ne!(cursor(vcx), first);
}

#[gpui::test]
fn a_pointer_on_its_way_into_a_submenu_keeps_it_open(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = open("context menu", cx);
    let sub = |vcx: &mut VisualTestContext| view.read_with(vcx, |t, _| t.fx.menu.as_ref()?.sub);
    let row = |vcx: &mut VisualTestContext, name: &str| {
        of(vcx, is_row)
            .into_iter()
            .find(|r| r.label() == Some(name))
            .unwrap_or_else(|| panic!("no row {name}"))
            .bounds()
    };
    let move_to = |vcx: &mut VisualTestContext, at: Point<Pixels>| {
        vcx.simulate_mouse_move(at, None, Modifiers::default());
        settle(&view, vcx, true);
    };
    let (status, assign) = (row(vcx, "Status"), row(vcx, "Assign"));
    move_to(vcx, status.center());
    assert_eq!(sub(vcx), Some(Sub::Status));
    // Down and towards the submenu, across "Assign": the submenu stays.
    let across = point(status.center().x + px(70.), assign.center().y);
    move_to(vcx, across);
    assert_eq!(sub(vcx), Some(Sub::Status), "crossing a sibling row");
    // Resting there, the row counts.
    vcx.executor().advance_clock(ui::motion::AIM_REST);
    settle(&view, vcx, true);
    assert_eq!(sub(vcx), Some(Sub::Assign), "resting on it");
    // Straight down is not on the way anywhere: the next row counts at once.
    move_to(vcx, status.center());
    assert_eq!(sub(vcx), Some(Sub::Status));
    move_to(vcx, point(status.center().x, assign.center().y));
    assert_eq!(sub(vcx), Some(Sub::Assign), "moving down");
}

#[gpui::test]
fn home_and_end_reach_the_ends_of_a_context_menu(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = open("context menu", cx);
    let at = |vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| t.fx.menu.as_ref().expect("open").sel[0])
    };
    vcx.simulate_keystrokes("end");
    settle(&view, vcx, false);
    let last = at(vcx);
    assert!(last > 5, "{last}");
    vcx.simulate_keystrokes("home");
    settle(&view, vcx, false);
    assert_eq!(at(vcx), 0);
}

#[gpui::test]
fn the_highlighted_row_under_a_search_field_is_spoken(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = open("detail status picker", cx);
    let said = || ui::said_choice("list").expect("a row was spoken");
    let first = said();
    vcx.simulate_keystrokes("down");
    settle(&view, vcx, true);
    let next = said();
    assert_ne!(first, next);
    view.read_with(vcx, |t, _| {
        let p = t.picker.as_ref().expect("the picker");
        assert!(next.starts_with(&p.shown[p.sel].label), "{next}");
    });
    vcx.simulate_keystrokes("escape");
    settle(&view, vcx, true);
    assert_eq!(
        ui::said_choice("list"),
        None,
        "said again on the next opening"
    );

    // The days of the calendar, as the cursor walks them.
    let (_fx2, view, vcx) = open("detail due date picker", cx);
    let mut days = vec![];
    for key in [
        "down", "down", "down", "down", "down", "down", "down", "down", "right",
    ] {
        vcx.simulate_keystrokes(key);
        settle(&view, vcx, true);
        days.extend(ui::said_choice("calendar"));
    }
    days.dedup();
    assert!(
        days.len() > 1,
        "the day under the cursor is spoken: {days:?}"
    );
}
