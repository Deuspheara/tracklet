//! What the controls built on the foundation tell assistive technology, and how they answer the
//! keyboard: role, name, state, activation by Enter and Space, and nothing at all while disabled.
use super::*;
use crate::a11y::{Role, controls, named};
use gpui::{
    Context, IntoElement, KeyUpEvent, Keystroke, Render, TestAppContext, VisualTestContext, Window,
    div, prelude::*,
};

#[derive(Default)]
struct Demo {
    saves: usize,
    deletes: usize,
    refused: usize,
    checked: bool,
    on: bool,
    tab: usize,
    opened: usize,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(
                button("save", "Save", BtnKind::Primary, false, cx).on_click(cx.listener(
                    |d, _, _, cx| {
                        d.saves += 1;
                        cx.notify();
                    },
                )),
            )
            .child(
                button("locked", "Locked", BtnKind::Secondary, true, cx)
                    .on_click(cx.listener(|d, _, _, _| d.refused += 1)),
            )
            .child(
                icon_btn("delete", "trash-2", cx)
                    .tooltip_with_shortcut("Delete", None)
                    .on_click(cx.listener(|d, _, _, _| d.deletes += 1)),
            )
            .child(
                check_box("agree", self.checked, cx)
                    .accessibility_label("Agree")
                    .on_change(crate::changed(cx, |d: &mut Demo, state, _, cx| {
                        d.checked = state == crate::CheckboxState::Checked;
                        cx.notify();
                    })),
            )
            .child(
                toggle("alerts", self.on, false, cx)
                    .accessibility_label("Alerts")
                    .on_change(crate::changed(cx, |d: &mut Demo, on, _, cx| {
                        d.on = on;
                        cx.notify();
                    })),
            )
            .child(
                toggle("frozen", true, true, cx)
                    .accessibility_label("Frozen")
                    .on_change(crate::changed(cx, |d: &mut Demo, _: bool, _, _| {
                        d.refused += 1
                    })),
            )
            .child(segmented_bar("layout", cx).children(
                ["List", "Board"].into_iter().enumerate().map(|(i, label)| {
                    segment(label, label, self.tab == i, cx).on_click(cx.listener(
                        move |d, _, _, cx| {
                            d.tab = i;
                            cx.notify();
                        },
                    ))
                }),
            ))
            .child(
                tab_button("overview", "Overview", true, cx).on_click(cx.listener(
                    |d, _, _, cx| {
                        d.opened += 1;
                        cx.notify();
                    },
                )),
            )
    }
}

fn demo(cx: &mut TestAppContext) -> (gpui::Entity<Demo>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, vcx) = cx.add_window_view(|_, _| Demo::default());
    vcx.run_until_parked();
    (view, vcx)
}

/// A key down and up: GPUI activates a focused control on the release.
fn press(vcx: &mut VisualTestContext, key: &'static str) {
    vcx.simulate_keystrokes(key);
    vcx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    });
    vcx.run_until_parked();
}

/// Press Tab until the control named `name` has focus.
fn focus(vcx: &mut VisualTestContext, name: &str) {
    for _ in 0..20 {
        vcx.simulate_keystrokes("tab");
        vcx.run_until_parked();
        if vcx.update(|window, _| named(window, name).focused() == Some(true)) {
            return;
        }
    }
    panic!("Tab never reaches {name}");
}

#[gpui::test]
fn every_control_has_a_role_a_name_and_its_state(cx: &mut TestAppContext) {
    let (_view, vcx) = demo(cx);
    let said: Vec<_> = vcx.update(|window, _| {
        controls(window)
            .iter()
            .map(|c| {
                (
                    c.role().unwrap(),
                    c.label().unwrap_or("").to_string(),
                    c.checked(),
                    c.selected(),
                    c.disabled() == Some(true),
                )
            })
            .collect()
    });
    let row = |role, name: &str, checked, selected, disabled| {
        (role, name.to_string(), checked, selected, disabled)
    };
    assert_eq!(
        said,
        [
            row(Role::Button, "Save", None, None, false),
            row(Role::Button, "Locked", None, None, true),
            row(Role::Button, "Delete", None, None, false),
            row(Role::CheckBox, "Agree", Some(false), None, false),
            row(Role::Switch, "Alerts", Some(false), None, false),
            row(Role::Switch, "Frozen", Some(true), None, true),
            row(Role::Tab, "List", None, Some(true), false),
            row(Role::Tab, "Board", None, Some(false), false),
            row(Role::Tab, "Overview", None, Some(true), false),
        ]
    );
}

#[gpui::test]
fn enter_and_space_work_the_controls_and_states_follow(cx: &mut TestAppContext) {
    let (view, vcx) = demo(cx);
    focus(vcx, "Save");
    press(vcx, "enter");
    press(vcx, "space");
    focus(vcx, "Delete");
    press(vcx, "enter");
    focus(vcx, "Agree");
    press(vcx, "space");
    focus(vcx, "Alerts");
    press(vcx, "space");
    // A tab list is one stop, on the chosen tab; the arrows move inside it.
    focus(vcx, "List");
    vcx.simulate_keystrokes("right");
    vcx.run_until_parked();
    vcx.update(|window, _| assert_eq!(named(window, "Board").focused(), Some(true)));
    view.read_with(vcx, |d, _| assert_eq!(d.tab, 0, "moving does not choose"));
    press(vcx, "enter");
    vcx.run_until_parked();
    // The header tab after the list takes the keyboard too.
    vcx.simulate_keystrokes("tab");
    press(vcx, "enter");
    vcx.run_until_parked();
    view.read_with(vcx, |d, _| {
        assert_eq!(
            (d.saves, d.deletes, d.checked, d.on, d.tab, d.opened),
            (2, 1, true, true, 1, 1)
        );
    });
    vcx.update(|window, _| {
        assert_eq!(named(window, "Agree").checked(), Some(true));
        assert_eq!(named(window, "Alerts").checked(), Some(true));
        assert_eq!(named(window, "Board").selected(), Some(true));
    });
}

#[gpui::test]
fn disabled_controls_take_no_click_and_no_focus(cx: &mut TestAppContext) {
    let (view, vcx) = demo(cx);
    for name in ["Locked", "Frozen"] {
        let at = vcx.update(|window, _| named(window, name).bounds().center());
        vcx.simulate_click(at, Default::default());
    }
    for _ in 0..20 {
        vcx.simulate_keystrokes("tab");
        vcx.run_until_parked();
        vcx.update(|window, _| {
            for name in ["Locked", "Frozen"] {
                assert_ne!(named(window, name).focused(), Some(true), "{name}");
            }
        });
    }
    view.read_with(vcx, |d, _| assert_eq!(d.refused, 0));
}
