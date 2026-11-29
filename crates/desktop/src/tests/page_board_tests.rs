//! Boards of the pages that are not one team's board: My issues, a project, a cycle; statuses
//! shared between teams; empty columns left off.
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go, teams};
use crate::app::Tracklet;
use crate::data::View;
use crate::screens::board::ColKey;
use crate::screens::projects::DetailTab;
use gpui::{Entity, TestAppContext, VisualTestContext};
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;

fn showing_board(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> bool {
    view.read_with(vcx, |t, _| t.showing_board())
}

fn keys(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    settle(view, vcx, false);
}

#[gpui::test]
fn my_issues_a_project_and_a_cycle_each_remember_their_layout(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let (project, cycle) =
        view.read_with(vcx, |t, _| (t.lookup.projects[0].id, t.lookup.cycles[0].id));
    go(&view, vcx, View::MyIssues);
    click(&view, vcx, "fx-display-btn");
    click(&view, vcx, "fx-mode-board");
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    settle(&view, vcx, false);
    assert!(showing_board(&view, vcx));
    // The tabs keep their keys, and Created is a board of the same page.
    keys(&view, vcx, "2");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.my_ui.tab, crate::screens::MyTab::Created);
        assert!(t.showing_board());
    });

    go(&view, vcx, View::Cycle(cycle));
    assert!(!showing_board(&view, vcx), "its own choice");
    keys(&view, vcx, "shift-v");
    assert!(showing_board(&view, vcx));

    view.update_in(vcx, |t, w, cx| t.open_project(project, w, cx));
    view.update(vcx, |t, cx| {
        t.proj.tab = DetailTab::Issues;
        cx.notify();
    });
    settle(&view, vcx, false);
    assert!(!showing_board(&view, vcx));
    keys(&view, vcx, "shift-v");
    assert!(showing_board(&view, vcx));
    keys(&view, vcx, "shift-v");
    assert!(!showing_board(&view, vcx));

    go(&view, vcx, View::MyIssues);
    assert!(showing_board(&view, vcx));
    let saved = view.update(vcx, |t, _| {
        let s = t.window_state_snapshot();
        s.workspaces[&t.workspace_id().to_string()]
            .board_pages
            .clone()
    });
    assert_eq!(saved, [format!("cycle:{cycle}"), "my-issues".into()]);
}

#[gpui::test]
fn teams_share_a_status_column_and_a_card_keeps_to_its_team(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let teams = teams(&view, vcx);
    let (first, second) = (teams[0], teams[1]);
    // One issue of each team for me, and a status only the first team has.
    let lone = Uuid::from_u128(0xb10c);
    let (mine, theirs) = view.update(vcx, |t, cx| {
        let of = |team: Uuid| {
            t.sync.read(|c| {
                c.pool
                    .by_index(ModelKind::Issue, "team_id", team)
                    .map(|r| r.id)
                    .next()
                    .expect("an issue")
            })
        };
        let (mine, theirs) = (of(first), of(second));
        let me = t.me;
        t.set_field(&[mine, theirs], "assignee_id", Value::Id(me), cx);
        let status = WorkflowState {
            id: lone,
            team_id: first,
            name: "Blocked".into(),
            kind: 2,
            position: "z".into(),
            color: "#8d969a".into(),
        };
        let add = Op::Insert {
            model: ModelKind::WorkflowState,
            id: lone,
            fields: status.to_fields(),
        };
        t.mutate(vec![add], cx);
        (mine, theirs)
    });
    go(&view, vcx, View::MyIssues);
    keys(&view, vcx, "shift-v");

    let column = |view: &Entity<Tracklet>, vcx: &mut VisualTestContext, name: &str| {
        view.read_with(vcx, |t, _| {
            let scope = t.board_scope().expect("a board");
            assert!(scope.teams.contains(&first) && scope.teams.contains(&second));
            let named: Vec<ColKey> = t
                .board_lists(&scope)
                .into_iter()
                .map(|(c, _)| c)
                .filter(|c| matches!(c, ColKey::State(s) if t.lookup.states[s].name == name))
                .collect();
            assert_eq!(named.len(), 1, "one {name} column for both teams");
            named[0]
        })
    };
    let state_of = |view: &Entity<Tracklet>, vcx: &mut VisualTestContext, issue: Uuid| {
        view.read_with(vcx, |t, _| {
            let id = t
                .sync
                .read(|c| c.pool.get(ModelKind::Issue, issue)?.id_field("state_id"))
                .expect("a status");
            let s = &t.lookup.states[&id];
            (s.team, s.name.clone())
        })
    };
    let done = column(&view, vcx, "Done");
    for (issue, team) in [(mine, first), (theirs, second)] {
        view.update(vcx, |t, cx| t.place_card(issue, done, 0, false, cx));
        settle(&view, vcx, false);
        assert_eq!(state_of(&view, vcx, issue), (team, "Done".into()));
    }
    // The second team has no such status: its card stays, and the reason is said.
    let blocked = column(&view, vcx, "Blocked");
    view.update(vcx, |t, cx| t.place_card(theirs, blocked, 0, false, cx));
    settle(&view, vcx, false);
    assert_eq!(state_of(&view, vcx, theirs), (second, "Done".into()));
    view.read_with(vcx, |t, _| {
        let said = &t.toasts.last().expect("a message").0;
        assert!(said.ends_with("has no Blocked status"), "{said}");
    });
}

#[gpui::test]
fn empty_columns_can_be_left_off_the_board(cx: &mut TestAppContext) {
    let _g = serial();
    ui::force_probes();
    let (_fx, view, vcx) = boot_scene(cx, (2400., 900.));
    let team = teams(&view, vcx)[0];
    go(&view, vcx, View::Board(team));
    view.update(vcx, |t, cx| {
        // Everything in the first status, so that the others are empty.
        let all = t.query.ids().to_vec();
        let state = t.lookup.states_by_team[&team][0];
        t.set_field(&all, "state_id", Value::Id(state), cx);
    });
    settle(&view, vcx, false);
    let drawn = |vcx: &mut VisualTestContext, key: &str| {
        vcx.update(|_, cx| ui::probe_of(cx, key)).is_some()
    };
    assert!(drawn(vcx, "col-1"), "every column by default");
    click(&view, vcx, "fx-display-btn");
    click(&view, vcx, "fx-t-columns");
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert!(!t.fx.display.show_empty_columns));
    assert!(drawn(vcx, "hidden-col-1"), "listed with the hidden ones");
    // It fills again as soon as the switch is turned back.
    view.update(vcx, |t, cx| {
        t.set_display_opts(|d| d.show_empty_columns = true, cx)
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        let scope = t.board_scope().expect("a board");
        assert_eq!(scope.teams, [team]);
        assert_eq!(scope.key, team.to_string(), "the team's remembered columns");
    });
}
