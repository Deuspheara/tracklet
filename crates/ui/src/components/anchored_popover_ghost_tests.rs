//! A popover built for a closed owner fades out.

use super::*;

#[test]
fn a_popover_built_for_a_closed_owner_fades_out_by_itself() {
    let build = || anchored_popover("p", Target::Point(point(px(0.), px(0.))), gpui::div());
    assert!(build().exit.is_none());
    crate::components::set_trap_exiting(true);
    let ghost = build().exit(None);
    crate::components::set_trap_exiting(false);
    assert_eq!(ghost.exit, Some(motion::EXIT_FAST));
}

struct Page {
    closing: bool,
    row: usize,
    page: usize,
}

impl gpui::Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let row = div()
            .w(px(120.))
            .h(px(40.))
            .on_mouse_down(MouseButton::Left, cx.listener(|p, _, _, _| p.row += 1));
        let menu = anchored_popover(
            "m",
            Target::Point(point(px(50.), px(50.))),
            div().child(row),
        )
        .exit(self.closing.then_some(std::time::Duration::from_secs(60)));
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, cx.listener(|p, _, _, _| p.page += 1))
            .child(menu)
    }
}

#[gpui::test]
fn a_fading_menu_takes_no_click_and_leaves_the_page_usable(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, _| Page {
        closing: false,
        row: 0,
        page: 0,
    });
    cx.run_until_parked();
    let menu = cx.update(|_, cx| popover_bounds_of(cx, "m")).unwrap();
    let inside = menu.center();
    cx.simulate_click(inside, gpui::Modifiers::default());
    assert_eq!(view.read_with(cx, |p, _| p.row), 1, "open: the row answers");

    view.update(cx, |p, cx| {
        p.closing = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_click(inside, gpui::Modifiers::default());
    assert_eq!(view.read_with(cx, |p, _| (p.row, p.page)), (1, 0));
    cx.simulate_click(point(px(600.), px(400.)), gpui::Modifiers::default());
    assert_eq!(view.read_with(cx, |p, _| p.page), 1, "the page answers");
}
