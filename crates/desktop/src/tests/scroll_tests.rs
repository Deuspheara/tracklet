//! Pages taller than the window scroll with the wheel: the overview and milestones of a project.
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::go;
use crate::app::Tracklet;
use crate::data::View;
use crate::screens::projects::DetailTab;
use gpui::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent, TestAppContext,
    TouchPhase, VisualTestContext, point, px,
};

fn probe(vcx: &mut VisualTestContext, key: &str) -> Bounds<Pixels> {
    vcx.update(|_, cx| ui::probe_of(cx, key))
        .unwrap_or_else(|| panic!("no probe {key}"))
}

/// Wheels down in the middle of the `area` probe and returns how far the `block` probe moved up.
fn scrolled(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, area: &str, block: &str) -> f32 {
    let at = probe(vcx, area).center();
    let before = probe(vcx, block).top();
    vcx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-300.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    settle(view, vcx, false);
    f32::from(before - probe(vcx, block).top())
}

#[gpui::test]
fn the_project_overview_scrolls(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 500.));
    let id = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    go(&view, vcx, View::Project(id));
    settle(&view, vcx, true);
    let moved = scrolled(&view, vcx, "lq|pd-overview|", "lq|pd-overview|title");
    assert!(moved > 100., "the overview moved {moved}px");
}

#[gpui::test]
fn the_project_milestones_tab_scrolls(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 220.));
    let id = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    go(&view, vcx, View::Project(id));
    view.update(vcx, |t, cx| {
        t.proj.tab = DetailTab::Milestones;
        cx.notify();
    });
    settle(&view, vcx, true);
    let moved = scrolled(&view, vcx, "pd-milestones", "pd-milestones-title");
    assert!(moved > 30., "the milestones tab moved {moved}px");
}

#[gpui::test]
fn the_scrollbar_thumb_drags_the_page(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 500.));
    let id = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    go(&view, vcx, View::Project(id));
    settle(&view, vcx, true);
    // A first turn of the wheel brings the bar up.
    let area = "lq|pd-overview|";
    let block = "lq|pd-overview|title";
    let start = probe(vcx, block).top();
    let box_ = probe(vcx, area);
    vcx.simulate_event(ScrollEvent {
        position: box_.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-5.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    settle(&view, vcx, false);
    // The thumb sits at the area's right edge, near its top.
    let thumb = point(box_.right() - px(6.), box_.top() + px(20.));
    vcx.simulate_mouse_move(thumb, None, Modifiers::default());
    settle(&view, vcx, false);
    vcx.simulate_mouse_down(thumb, MouseButton::Left, Modifiers::default());
    settle(&view, vcx, false);
    let to = point(thumb.x, thumb.y + px(80.));
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    settle(&view, vcx, false);
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    settle(&view, vcx, false);
    let moved = f32::from(start - probe(vcx, block).top());
    assert!(moved > 80., "dragging 80px moved the page {moved}px");
}
