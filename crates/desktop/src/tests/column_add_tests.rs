//! The `+` button of a board column opens the create modal with that column's status.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::Overlay;
use gpui::{Modifiers, TestAppContext};

#[gpui::test]
fn board_column_plus_creates_in_that_status(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1280., 800.));
    vcx.simulate_keystrokes("shift-v");
    settle(&view, vcx, false);
    let second = view.read_with(vcx, |t, _| {
        t.lookup.states_by_team[&t.current_team().unwrap()][1]
    });
    let button = vcx
        .update(|_, cx| ui::bounds_of(cx, "col-add-1"))
        .expect("second column has an add button");
    vcx.simulate_click(button.center(), Modifiers::default());
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::Create);
        assert_eq!(t.create.as_ref().unwrap().state, Some(second));
    });
}
