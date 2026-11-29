//! Board flows on `TestAppContext`: arrow / J K cursor movement that scrolls the card into view,
//! wheel scrolling (sideways pans the board, vertical stays in the column) and edge auto-scroll
//! while dragging.
use super::*;
use gpui::{
    Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent, TouchPhase, point, px, size,
};

const TEAM: Uuid = Uuid::from_u128(2);

/// A 960 px wide board with one issue in Backlog, twenty in Todo and one in Done.
fn board(cx: &mut TestAppContext) -> (Fixture, gpui::Entity<Tracklet>, &mut VisualTestContext) {
    ui::force_probes();
    let (fx, view, vcx) = boot_n(cx, 22);
    vcx.simulate_resize(size(px(960.), px(600.)));
    let (backlog, done) = (fx.states[0], fx.states[3]);
    let (first, last) = (fx.issues[0], fx.issues[21]);
    view.update_in(vcx, |t, window, cx| {
        t.set_field(&[first], "state_id", Value::Id(backlog), cx);
        t.set_field(&[last], "state_id", Value::Id(done), cx);
        t.set_view(View::Board(TEAM), window, cx);
    });
    settle(&view, vcx);
    (fx, view, vcx)
}

/// Two frames: scroll requests apply while laying out the next one.
fn settle(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) {
    for _ in 0..2 {
        vcx.run_until_parked();
        view.update_in(vcx, |_, _, cx| cx.notify());
    }
    vcx.run_until_parked();
}

fn offsets(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext, column: Uuid) -> (f32, f32) {
    view.read_with(vcx, |t, _| {
        (
            f32::from(t.board_ui.scroll.offset().x),
            t.board_ui
                .columns
                .get(&column)
                .map_or(0., |c| f32::from(c.offset().y)),
        )
    })
}

fn probe(vcx: &mut VisualTestContext, key: &str) -> gpui::Bounds<Pixels> {
    vcx.update(|_, cx| ui::probe_of(cx, key))
        .unwrap_or_else(|| panic!("no probe {key}"))
}

fn wheel(vcx: &mut VisualTestContext, at: Point<Pixels>, dx: f32, dy: f32) {
    vcx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
}

#[gpui::test]
fn board_keys_move_between_columns_and_scroll_the_card_into_view(cx: &mut TestAppContext) {
    let (fx, view, vcx) = board(cx);
    let current = |view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| t.current_id())
    };
    let at_rest = current(&view, vcx);
    vcx.simulate_keystrokes("j");
    settle(&view, vcx);
    assert!(view.read_with(vcx, |t, _| t.board_ui.kbd_cursor));
    assert_eq!(
        current(&view, vcx),
        at_rest,
        "the first press only shows it"
    );
    vcx.simulate_keystrokes("left");
    settle(&view, vcx);
    assert_eq!(current(&view, vcx), Some(fx.issues[0]), "Backlog card");
    vcx.simulate_keystrokes("right");
    settle(&view, vcx);
    assert_eq!(current(&view, vcx), Some(fx.issues[1]), "first Todo card");
    for _ in 0..19 {
        vcx.simulate_keystrokes("j");
    }
    settle(&view, vcx);
    assert_eq!(current(&view, vcx), Some(fx.issues[20]), "last Todo card");
    assert!(offsets(&view, vcx, fx.states[1]).1 < 0., "column scrolled");
    let area = probe(vcx, "board");
    let card = probe(vcx, "card-1-19");
    assert!(card.bottom() <= area.bottom() + px(1.), "card is visible");
    // In Progress is empty, so the next stop is Done, off screen at this width.
    vcx.simulate_keystrokes("right");
    settle(&view, vcx);
    assert_eq!(current(&view, vcx), Some(fx.issues[21]));
    assert!(offsets(&view, vcx, fx.states[1]).0 < 0., "board panned");
    let card = probe(vcx, "card-3-0");
    assert!(
        card.right() <= area.right() + px(1.),
        "card {card:?} in {area:?}"
    );
    vcx.simulate_keystrokes("left left");
    settle(&view, vcx);
    assert_eq!(current(&view, vcx), Some(fx.issues[0]));
    assert!(
        offsets(&view, vcx, fx.states[1]).0 > -4.,
        "back to the start"
    );
}

#[gpui::test]
fn board_wheel_scrolls_the_column_or_the_board_never_both(cx: &mut TestAppContext) {
    let (fx, view, vcx) = board(cx);
    let todo = probe(vcx, "col-1");
    let over = point(todo.left() + px(40.), todo.top() + px(150.));
    wheel(vcx, over, 0., -120.);
    settle(&view, vcx);
    let (x, y) = offsets(&view, vcx, fx.states[1]);
    assert_eq!(x, 0., "a vertical swipe leaves the board where it is");
    assert!(y < 0., "the column scrolled");
    wheel(vcx, over, -200., 0.);
    settle(&view, vcx);
    let (x2, y2) = offsets(&view, vcx, fx.states[1]);
    assert!(x2 < 0., "a sideways swipe pans the board");
    assert_eq!(y2, y, "and leaves the column where it is");
}

#[gpui::test]
fn board_drag_near_the_edge_pans_it(cx: &mut TestAppContext) {
    let (fx, view, vcx) = board(cx);
    let area = probe(vcx, "board");
    let card = probe(vcx, "card-0-0");
    let start = card.center();
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_move(
        start + point(px(20.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    vcx.simulate_mouse_move(
        point(area.right() - px(6.), start.y),
        MouseButton::Left,
        Modifiers::default(),
    );
    settle(&view, vcx);
    let first = offsets(&view, vcx, fx.states[1]).0;
    assert!(first < 0., "panned while the pointer rests at the edge");
    settle(&view, vcx);
    assert!(
        offsets(&view, vcx, fx.states[1]).0 < first,
        "and keeps panning"
    );
}
