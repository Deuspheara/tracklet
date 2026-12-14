//! Long lists build only the rows in view: what scrolls into view is there, at the place it would
//! have had if everything were built.
use super::popover_tests::{boot_scene, inside, serial, settle};
use crate::app::Tracklet;
use crate::data::View;
use gpui::{
    Entity, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px,
};
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;

const WIN: (f32, f32) = (1800., 500.);
const MANY: usize = 60;

fn wheel_to_end(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-100_000.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    settle(view, vcx, false);
}

#[gpui::test]
fn a_scrolled_board_column_shows_its_last_card(cx: &mut TestAppContext) {
    let _g = serial();
    ui::motion::force_reduce_motion();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let (team, state) = view.read_with(vcx, |t, _| {
        let team = t.lookup.teams[0].id;
        (team, t.lookup.states_by_team[&team][0])
    });
    // Sorted after everything the fixture holds, so the last one inserted is the last card.
    let ids: Vec<Uuid> = (0..MANY).map(|_| Uuid::now_v7()).collect();
    view.update(vcx, |t, cx| {
        let ops = ids
            .iter()
            .zip(fracindex::spread(MANY))
            .enumerate()
            .map(|(i, (id, key))| {
                let issue = Issue {
                    id: *id,
                    team_id: team,
                    number: 1000 + i as i64,
                    title: format!("Card {i}"),
                    description: LoroBytes::default(),
                    state_id: state,
                    priority: 0,
                    assignee_id: None,
                    delegate_agent_id: None,
                    label_ids: vec![],
                    estimate: None,
                    due_date: None,
                    parent_id: None,
                    project_id: None,
                    cycle_id: None,
                    sort_key: format!("z{key}"),
                    creator_id: t.me,
                    created_at: 0,
                    archived_at: None,
                };
                Op::Insert {
                    model: ModelKind::Issue,
                    id: *id,
                    fields: issue.to_fields(),
                }
            })
            .collect();
        t.mutate(ops, cx);
    });
    view.update_in(vcx, |t, w, cx| t.set_view(View::Board(team), w, cx));
    settle(&view, vcx, false);
    let card = |vcx: &mut VisualTestContext, id: Uuid| {
        vcx.update(|_, cx| ui::bounds_of(cx, &format!("bcard:{id}")))
    };
    let first = card(vcx, ids[0]).expect("the first added card is built");
    let last = ids[MANY - 1];
    assert!(
        card(vcx, last).is_none_or(|b| !inside(b, WIN)),
        "the last card starts below the window"
    );
    wheel_to_end(&view, vcx, first.center());
    let shown = card(vcx, last).expect("the last card is built");
    assert!(inside(shown, WIN), "the last card is on screen: {shown:?}");
}

#[gpui::test]
fn a_scrolled_inbox_shows_its_last_row(cx: &mut TestAppContext) {
    let _g = serial();
    ui::motion::force_reduce_motion();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let issue = view.read_with(vcx, |t, _| t.query.ids()[0]);
    view.update(vcx, |t, cx| {
        let ops = (0..MANY as i64)
            .map(|i| {
                let id = Uuid::now_v7();
                let notification = Notification {
                    id,
                    user_id: t.me,
                    kind: 0,
                    issue_id: Some(issue),
                    actor_id: t.me,
                    created_at: 1_000 + i,
                    read_at: None,
                };
                Op::Insert {
                    model: ModelKind::Notification,
                    id,
                    fields: notification.to_fields(),
                }
            })
            .collect();
        t.mutate(ops, cx);
    });
    view.update_in(vcx, |t, w, cx| t.set_view(View::Inbox, w, cx));
    settle(&view, vcx, false);
    let count = view.read_with(vcx, |t, _| t.inbox.len());
    assert!(count >= MANY, "the inbox holds {count} rows");
    let probe = |vcx: &mut VisualTestContext, i: usize| {
        vcx.update(|_, cx| ui::probe_of(cx, &format!("inbox-row-{i}")))
    };
    let first = probe(vcx, 0).expect("the first row is built");
    assert!(
        probe(vcx, count - 1).is_none(),
        "the last row is not built while far below the window"
    );
    wheel_to_end(&view, vcx, first.center());
    let shown = probe(vcx, count - 1).expect("the last row is built");
    assert!(inside(shown, WIN), "the last row is on screen: {shown:?}");
}
