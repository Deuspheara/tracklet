//! Display options: second-level groups, nested sub-issues, swimlanes and team defaults.
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::boot;
use crate::data::{View, *};
use crate::screens::filters::{Menu, MenuKind};
use gpui::{TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

type App = gpui::Entity<crate::app::Tracklet>;
const TEAM: Uuid = Uuid::from_u128(2);

fn display(view: &App, vcx: &mut VisualTestContext, f: impl FnOnce(&mut DisplayOpts)) {
    view.update(vcx, |t, cx| t.set_display_opts(f, cx));
    vcx.run_until_parked();
}

fn items(view: &App, vcx: &mut VisualTestContext) -> Vec<Item> {
    view.read_with(vcx, |t, _| t.items.clone())
}

#[gpui::test]
fn a_second_grouping_splits_each_group(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [a, b, c] = fx.issues[..] else {
        panic!("three issues")
    };
    view.update(vcx, |t, cx| {
        t.set_field(&[a, c], "priority", Value::Int(1), cx);
        t.set_field(&[b], "priority", Value::Int(3), cx);
    });
    display(&view, vcx, |d| d.sub_grouping = Grouping::Priority);
    let found = items(&view, vcx);
    assert!(
        matches!(
            found[..],
            [
                Item::Header { count: 3, .. },
                Item::Sub {
                    key: GroupKey::Priority(1),
                    count: 2
                },
                Item::Issue(x),
                Item::Issue(y),
                Item::Sub {
                    key: GroupKey::Priority(3),
                    count: 1
                },
                Item::Issue(z),
            ] if x == a && y == c && z == b
        ),
        "{found:?}"
    );
    // The keyboard walks the rows in the order shown.
    vcx.simulate_keystrokes("j j");
    view.read_with(vcx, |t, _| assert_eq!(t.current_id(), Some(b)));
}

#[gpui::test]
fn nested_sub_issues_follow_their_parent_and_stay_there(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [a, b, c] = fx.issues[..] else {
        panic!("three issues")
    };
    view.update(vcx, |t, cx| t.set_parent(&[a], Some(c), cx));
    display(&view, vcx, |d| d.nested = true);
    let order = |view: &App, vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| t.query.ids().to_vec())
    };
    assert_eq!(order(&view, vcx), [b, c, a]);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.list_ui.depth.get(&a), Some(&1));
        assert_eq!(t.list_ui.depth.get(&c), None);
    });
    // The parent moving to the top takes its sub-issue along.
    view.update(vcx, |t, cx| {
        t.set_field(&[c], "priority", Value::Int(1), cx)
    });
    vcx.run_until_parked();
    assert_eq!(order(&view, vcx), [c, a, b]);
}

#[gpui::test]
fn a_team_default_applies_to_everyone_and_own_choices_are_kept(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Team(TEAM), window, cx);
        t.set_display_opts(|d| d.grouping = Grouping::Priority, cx);
        t.set_team_default(cx);
        t.set_view(View::MyIssues, window, cx);
        t.set_display_opts(|d| d.grouping = Grouping::Assignee, cx);
        t.set_view(View::Team(TEAM), window, cx);
        assert_eq!(t.fx.display.grouping, Grouping::Priority, "the default");
        t.set_display_opts(|d| d.grouping = Grouping::None, cx);
        t.set_view(View::MyIssues, window, cx);
        assert_eq!(
            t.fx.display.grouping,
            Grouping::Assignee,
            "other lists keep theirs"
        );
        t.set_view(View::Team(TEAM), window, cx);
        assert_eq!(t.fx.display.grouping, Grouping::None, "my own choice");
        let base = t.display_baseline();
        assert_eq!(base.grouping, Grouping::Priority);
        t.set_display_opts(|d| *d = base, cx);
        t.set_view(View::MyIssues, window, cx);
        t.set_view(View::Team(TEAM), window, cx);
        assert_eq!(t.fx.display.grouping, Grouping::Priority, "reset");
    });
}

#[gpui::test]
fn swimlanes_split_the_board_and_a_drop_takes_both_properties(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let a = fx.issues[0];
    view.update(vcx, |t, cx| {
        t.set_field(&[a], "priority", Value::Int(1), cx)
    });
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Board(TEAM), window, cx);
        t.set_display_opts(|d| d.sub_grouping = Grouping::Priority, cx);
    });
    ui::force_probes();
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    for lane in ["lane:priority:1", "lane:priority:0"] {
        assert!(
            vcx.update(|_, cx| ui::bounds_of(cx, lane)).is_some(),
            "{lane}"
        );
    }
    let b = fx.issues[1];
    let done = crate::screens::board::ColKey::State(fx.states[3]);
    view.update(vcx, |t, cx| {
        t.drop_in_lane(b, done, GroupKey::Priority(1), cx)
    });
    let row = fx.sync.read(|c| c.pool.get(ModelKind::Issue, b).cloned());
    let row = row.expect("issue");
    assert_eq!(row.id_field("state_id"), Some(fx.states[3]));
    assert_eq!(row.int("priority"), 1);
}

#[gpui::test]
fn every_display_property_has_its_own_keyboard_stop(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.open_menu(Menu::new(MenuKind::Display), window, cx);
        let last = *Props::SHOWN.last().expect("properties");
        let was = t.fx.display.props.get(last);
        t.fx.menu.as_mut().expect("open").disp_sel = 8 + last;
        t.on_display_key("enter", window, cx);
        assert_eq!(t.fx.display.props.get(last), !was, "toggled, not reset");
        let controls = t.display_controls();
        let mut unique = controls.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), controls.len(), "{controls:?}");
    });
}

#[gpui::test]
fn a_boards_columns_offer_only_what_it_can_draw(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Board(TEAM), window, cx);
        t.set_display_opts(|d| d.grouping = Grouping::None, cx);
        t.open_menu(Menu::new(MenuKind::Display), window, cx);
        t.fx.menu.as_mut().expect("open").disp_sel = 1;
        // The board draws statuses, so the next choice comes after them.
        t.on_display_key("enter", window, cx);
        assert_eq!(t.fx.display.grouping, Grouping::Assignee);
        for _ in 0..3 {
            t.on_display_key("enter", window, cx);
            assert!(t.fx.display.grouping.makes_columns());
        }
        assert_eq!(t.fx.display.grouping, Grouping::Status);
    });
}
