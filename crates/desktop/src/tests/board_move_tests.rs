//! Board conventions with real clicks and keys: dragging cards to a position, collapsing and hiding
//! columns, keyboard moves with undo, inline properties and other groupings.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::{Grouping, View};
use gpui::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    point, px,
};
use model::*;
use uuid::Uuid;

type Vcx = VisualTestContext;

fn at(vcx: &mut Vcx, key: &str) -> Bounds<Pixels> {
    vcx.update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("{key} is not on screen"))
}

fn click(view: &Entity<Tracklet>, vcx: &mut Vcx, key: &str) {
    let b = at(vcx, key);
    vcx.simulate_click(b.center(), Modifiers::default());
    settle(view, vcx, false);
}

fn keys(view: &Entity<Tracklet>, vcx: &mut Vcx, k: &str) {
    vcx.simulate_keystrokes(k);
    settle(view, vcx, false);
}

fn drag_to(view: &Entity<Tracklet>, vcx: &mut Vcx, card: Uuid, to: Point<Pixels>) {
    let a = at(vcx, &format!("bcard:{card}"));
    let start = point(a.center().x, a.bottom() - px(4.));
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_move(
        start + point(px(14.), px(6.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    settle(view, vcx, false);
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
}

/// Cards of every column, by workflow state kind, in board order.
fn column(view: &Entity<Tracklet>, vcx: &mut Vcx, state: Uuid) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| {
        let mut v: Vec<(String, Uuid)> = t.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "state_id", state)
                .filter(|r| t.query.ids().contains(&r.id))
                .map(|r| (r.str("sort_key").to_string(), r.id))
                .collect()
        });
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    })
}

struct Board<'a> {
    view: Entity<Tracklet>,
    vcx: &'a mut Vcx,
    states: Vec<Uuid>,
    /// Index of a column with at least two cards.
    full: usize,
}

fn board(cx: &mut TestAppContext) -> (crate::harness::fixtures::Fixture, Board<'_>) {
    ui::motion::force_reduce_motion();
    let (fx, view, vcx) = boot_scene(cx, (1800., 1000.));
    view.update_in(vcx, |t, w, cx| {
        let team = t.lookup.teams[0].id;
        t.set_view(View::Board(team), w, cx)
    });
    settle(&view, vcx, false);
    let states = view.read_with(vcx, |t, _| {
        t.lookup.states_by_team[&t.lookup.teams[0].id].clone()
    });
    let full = (0..states.len())
        .find(|i| column(&view, vcx, states[*i]).len() >= 2)
        .expect("a column with two cards");
    (
        fx,
        Board {
            view,
            vcx,
            states,
            full,
        },
    )
}

#[gpui::test]
fn dragging_a_card_reorders_it_within_its_column(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx, state) = (b.view, b.vcx, b.states[b.full]);
    let before = column(&view, vcx, state);
    let top = at(vcx, &format!("bcard:{}", before[0]));
    drag_to(
        &view,
        vcx,
        before[1],
        point(top.center().x, top.top() + px(3.)),
    );
    let after = column(&view, vcx, state);
    assert_eq!(after[0], before[1], "now first");
    assert_eq!(after[1], before[0]);
    view.read_with(vcx, |t, _| assert!(t.detail.is_none()));
    // And back to the bottom.
    let area = at(vcx, &format!("col-{}", b.full));
    drag_to(
        &view,
        vcx,
        before[1],
        point(area.center().x, area.bottom() - px(20.)),
    );
    assert_eq!(column(&view, vcx, state).last(), Some(&before[1]));
}

#[gpui::test]
fn dragging_a_card_to_another_column_places_it_where_dropped(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx) = (b.view, b.vcx);
    let from = b.states[b.full];
    let to_ix = (0..b.states.len())
        .find(|i| *i != b.full && !column(&view, vcx, b.states[*i]).is_empty())
        .unwrap();
    let to = b.states[to_ix];
    let card = column(&view, vcx, from)[0];
    let head = column(&view, vcx, to)[0];
    let target = at(vcx, &format!("bcard:{head}"));
    drag_to(
        &view,
        vcx,
        card,
        point(target.center().x, target.top() + px(3.)),
    );
    assert_eq!(column(&view, vcx, to)[0], card);
    assert!(!column(&view, vcx, from).contains(&card));
    keys(&view, vcx, "cmd-z");
    assert!(column(&view, vcx, from).contains(&card), "one undo step");
}

#[gpui::test]
fn a_slipped_click_on_a_card_still_opens_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx) = (b.view, b.vcx);
    let card = column(&view, vcx, b.states[b.full])[0];
    let a = at(vcx, &format!("bcard:{card}"));
    let start = point(a.center().x, a.bottom() - px(4.));
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    let slip = start + point(px(3.), px(0.));
    vcx.simulate_mouse_move(slip, MouseButton::Left, Modifiers::default());
    settle(&view, vcx, false);
    vcx.simulate_mouse_up(slip, MouseButton::Left, Modifiers::default());
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(card))
    });
}

#[gpui::test]
fn column_menu_collapses_and_hides_columns(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx, i) = (b.view, b.vcx, b.full);
    let wide = at(vcx, &format!("col-{i}")).size.width;
    click(&view, vcx, &format!("col-more-{i}"));
    click(&view, vcx, "col-collapse");
    assert!(at(vcx, &format!("col-{i}")).size.width < wide / 4.);
    click(&view, vcx, &format!("col-{i}"));
    assert_eq!(at(vcx, &format!("col-{i}")).size.width, wide);
    click(&view, vcx, &format!("col-more-{i}"));
    click(&view, vcx, "col-hide");
    let team = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    view.read_with(vcx, |t, _| {
        assert!(t.list_ui.prefs.hidden.contains_key(&team.to_string()));
        assert!(t.board_order().iter().all(|id| t.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, *id)
                .and_then(|r| r.id_field("state_id"))
        }) != Some(b.states[i])));
    });
    click(&view, vcx, &format!("hidden-col-{i}"));
    assert_eq!(at(vcx, &format!("col-{i}")).size.width, wide);
}

#[gpui::test]
fn shift_arrows_move_the_cursor_card_with_undo(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx, state) = (b.view, b.vcx, b.states[b.full]);
    let before = column(&view, vcx, state);
    view.update(vcx, |t, cx| {
        t.cursor = t.query.ids().iter().position(|x| *x == before[0]).unwrap();
        t.board_ui.kbd_cursor = true;
        cx.notify();
    });
    settle(&view, vcx, false);
    keys(&view, vcx, "shift-down");
    let after = column(&view, vcx, state);
    assert_eq!((after[0], after[1]), (before[1], before[0]));
    view.read_with(vcx, |t, _| assert_eq!(t.current_id(), Some(before[0])));
    keys(&view, vcx, "shift-up");
    assert_eq!(column(&view, vcx, state), before);
    let dir = if b.full + 1 < b.states.len() {
        ("shift-right", b.full + 1)
    } else {
        ("shift-left", b.full - 1)
    };
    keys(&view, vcx, dir.0);
    assert!(column(&view, vcx, b.states[dir.1]).contains(&before[0]));
    view.read_with(vcx, |t, _| {
        assert_eq!(t.current_id(), Some(before[0]));
        assert!(!t.undo_toasts.is_empty(), "a column move offers Undo");
    });
    keys(&view, vcx, "cmd-z");
    assert_eq!(column(&view, vcx, state), before);
}

#[gpui::test]
fn card_properties_open_pickers_and_modifier_clicks_select(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx) = (b.view, b.vcx);
    let cards = column(&view, vcx, b.states[b.full]);
    let card = cards[0];
    for (key, kind) in [
        (format!("card0-priority:{card}"), "Priority"),
        (format!("card0-status:{card}"), "Status"),
        (format!("card0-assignee:{card}"), "Assignee"),
    ] {
        click(&view, vcx, &key);
        view.read_with(vcx, |t, _| {
            assert!(t.detail.is_none(), "{kind} must not open the issue");
            let p = t.picker.as_ref().expect(kind);
            assert_eq!(format!("{:?}", p.kind), kind);
            assert_eq!(p.targets, vec![card]);
        });
        keys(&view, vcx, "escape");
    }
    let point_of = |vcx: &mut Vcx, id: Uuid| {
        let a = at(vcx, &format!("bcard:{id}"));
        point(a.center().x, a.bottom() - px(4.))
    };
    let p = point_of(vcx, cards[0]);
    vcx.simulate_click(p, Modifiers::command());
    settle(&view, vcx, false);
    let p = point_of(vcx, cards[1]);
    vcx.simulate_click(p, Modifiers::shift());
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert!(t.detail.is_none());
        assert_eq!(t.multi, [cards[0], cards[1]].into());
    });
}

#[gpui::test]
fn board_groups_by_priority_and_drop_sets_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, b) = board(cx);
    let (view, vcx) = (b.view, b.vcx);
    view.update(vcx, |t, cx| {
        t.set_display_opts(|d| d.grouping = Grouping::Priority, cx)
    });
    settle(&view, vcx, false);
    let card = view.read_with(vcx, |t, _| t.board_order()[0]);
    let prio = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.read_with(vcx, |t, _| {
            t.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, card)
                    .map(|r| r.int("priority"))
            })
        })
    };
    let from = prio(&view, vcx).unwrap();
    // Columns run Urgent, High, Medium, Low, None.
    let target = if from == 2 { (2, 3) } else { (1, 2) };
    let area = at(vcx, &format!("col-{}", target.0));
    drag_to(
        &view,
        vcx,
        card,
        point(area.center().x, area.bottom() - px(20.)),
    );
    assert_eq!(prio(&view, vcx), Some(target.1));
}
