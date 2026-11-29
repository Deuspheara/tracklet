//! Dashboards and Pulse with real clicks and keys: making one, renaming it, changing, moving
//! and removing charts, deleting with undo, and the feed of updates.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers), harness
//! fixture `default`.
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go};
use crate::app::Tracklet;
use crate::data::insights::Dimension;
use crate::data::{PulseSource, TileKind, TileScope, View, tile_issue_ids};
use gpui::{Entity, TestAppContext, VisualTestContext};
use uuid::Uuid;

// Tall enough for two rows of charts.
const WIN: (f32, f32) = (1440., 1100.);

type Vcx = VisualTestContext;

fn keys(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

fn shown(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Uuid {
    view.read_with(vcx, |t, _| match t.view {
        View::Dashboard(id) => id,
        ref other => panic!("not on a dashboard: {other:?}"),
    })
}

fn kinds(view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid) -> Vec<(TileKind, Dimension)> {
    view.read_with(vcx, |t, _| {
        let tiles = t.dashboard(id).expect("the dashboard").tiles();
        tiles.into_iter().map(|(_, t)| (t.kind, t.slice)).collect()
    })
}

#[gpui::test]
fn a_dashboard_is_made_arranged_and_deleted(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    click(&view, vcx, "nav-more");
    click(&view, vcx, "more-dashboards");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Dashboards));
    click(&view, vcx, "empty-new-dashboard");
    let id = shown(&view, vcx);
    use Dimension as D;
    use TileKind as K;
    assert_eq!(
        kinds(&view, vcx, id),
        [
            (K::Columns, D::Status),
            (K::Trend, D::Status),
            (K::Columns, D::Assignee),
            (K::Columns, D::Priority),
        ]
    );

    // The name is typed in place.
    click(&view, vcx, "dash-name");
    keys(&view, vcx, "cmd-a");
    vcx.simulate_input("Delivery");
    keys(&view, vcx, "enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.dashboard_name(id), "Delivery");
    });

    // A chart becomes a figure over one team's issues.
    click(&view, vcx, "dash-0-kind");
    click(&view, vcx, "dash-choice-2");
    click(&view, vcx, "dash-0-scope");
    click(&view, vcx, "dash-choice-1");
    view.read_with(vcx, |t, _| {
        let (_, tile) = t.dashboard(id).unwrap().tiles()[0].clone();
        assert_eq!(tile.kind, K::Number);
        assert_eq!(tile.scope, TileScope::Team(t.lookup.teams[0].id));
    });

    // Moved and removed from its menu, added at the end.
    click(&view, vcx, "dash-0-more");
    click(&view, vcx, "dash-later");
    assert_eq!(kinds(&view, vcx, id)[1].0, K::Number);
    click(&view, vcx, "dash-0-more");
    click(&view, vcx, "dash-remove");
    assert_eq!(kinds(&view, vcx, id).len(), 3);
    keys(&view, vcx, "cmd-z");
    assert_eq!(kinds(&view, vcx, id).len(), 4);
    click(&view, vcx, "dash-add");
    assert_eq!(kinds(&view, vcx, id).len(), 5);

    // Deleting goes back to the list, and undo brings it back.
    click(&view, vcx, "dash-more");
    click(&view, vcx, "dash-delete");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Dashboards);
        assert!(t.dashboards().is_empty());
    });
    keys(&view, vcx, "cmd-z");
    click(&view, vcx, "dash-row-0");
    assert_eq!(shown(&view, vcx), id);
    assert_eq!(kinds(&view, vcx, id).len(), 5);
}

#[gpui::test]
fn the_charts_follow_the_issues(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Dashboards);
    click(&view, vcx, "empty-new-dashboard");
    let id = shown(&view, vcx);
    let issues = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.update(vcx, |t, _| {
            let d = t.dashboard(id).unwrap();
            match &t.dashboard_data(&d)[0] {
                crate::screens::TileData::Columns(r) => r.issues,
                _ => panic!("the first chart is columns"),
            }
        })
    };
    let before = issues(&view, vcx);
    assert!(before > 0);
    view.update(vcx, |t, cx| {
        let (lookup, today) = (t.lookup.clone(), crate::data::today());
        let counted = t
            .sync
            .read(|c| tile_issue_ids(c, &lookup, TileScope::All, today));
        let op = protocol::Op::Archive {
            model: model::ModelKind::Issue,
            id: counted[0],
        };
        t.mutate(vec![op], cx);
    });
    settle(&view, vcx, false);
    assert_eq!(issues(&view, vcx), before - 1);
}

#[gpui::test]
fn pulse_gathers_updates_and_opens_what_they_are_about(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    click(&view, vcx, "nav-more");
    click(&view, vcx, "more-pulse");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Pulse);
        let all = t.pulse_listed();
        assert!(all.windows(2).all(|w| w[0].at >= w[1].at), "newest first");
    });
    click(&view, vcx, "pulse-tab-initiatives");
    let first = view.read_with(vcx, |t, _| {
        let listed = t.pulse_listed();
        assert!(!listed.is_empty());
        let only = listed
            .iter()
            .all(|i| matches!(i.source, PulseSource::Initiative(_)));
        assert!(only);
        listed[0].source
    });
    click(&view, vcx, "pulse-item-0");
    let PulseSource::Initiative(about) = first else {
        unreachable!()
    };
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Initiative(about)));
}
