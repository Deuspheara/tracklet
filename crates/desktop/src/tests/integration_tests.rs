//! End-to-end smoke flow on `TestAppContext`: G chords, open an issue, due date and milestone by
//! keyboard, Cmd-[ back, window-state restore, saved view, list/board switch, status with undo/redo.
//! Asserts no panic and the key state after each step; details live in the focused test files.
use super::*;
use crate::app::FavKind;
use crate::data::{Filter, ViewScope, today};
use crate::services::window_state::WindowState;
use protocol::Op;

fn field(fx: &Fixture, id: Uuid, f: &str) -> Option<Value> {
    fx.sync.read(|c| {
        c.pool
            .get(ModelKind::Issue, id)
            .and_then(|r| r.get(f).cloned())
    })
}

#[gpui::test]
fn smoke_navigate_edit_save_view_board_and_undo(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (team, ws) = (Uuid::from_u128(2), Uuid::from_u128(1));
    let project = Uuid::from_u128(900);
    let issue = fx.issues[0];

    // Seed: a project with one milestone; the first issue belongs to the project.
    view.update_in(vcx, |t, window, cx| {
        let p = Project {
            id: project,
            name: "Roadmap".into(),
            summary: String::new(),
            state: 1,
            lead_id: None,
            start_date: None,
            target_date: None,
            color: "#5f64d5".into(),
            archived_at: None,
        };
        let mut f = Fields::new();
        f.insert("project_id".into(), Value::Id(project));
        t.mutate(
            vec![
                Op::Insert {
                    model: ModelKind::Project,
                    id: project,
                    fields: p.to_fields(),
                },
                Op::Update {
                    model: ModelKind::Issue,
                    id: issue,
                    fields: f,
                },
            ],
            cx,
        );
        t.open_milestone_dialog(project, None, window, cx);
        t.proj.name.update(cx, |i, cx| i.set_text("Beta", cx));
        t.submit_project_dialog(cx);
    });
    let beta = view.read_with(vcx, |t, _| t.milestone_rows(project)[0].id);

    vcx.update(|window, cx| {
        let f = view.read(cx).focus.clone();
        window.focus(&f, cx);
    });
    vcx.run_until_parked();

    // G chords walk the app and build history.
    let team_view = view.read_with(vcx, |t, _| t.view.clone());
    vcx.simulate_keystrokes("g i");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
    vcx.simulate_keystrokes("g m");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::MyIssues));
    vcx.simulate_keystrokes("g p");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Projects));
    vcx.simulate_keystrokes("g c");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Cycles));
    vcx.simulate_keystrokes("g v");
    view.read_with(vcx, |t, _| assert_eq!(t.view, team_view));

    // Open the issue; due date by keyboard.
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("d");
    vcx.simulate_input("tomorrow");
    vcx.simulate_keystrokes("enter");
    assert_eq!(
        field(&fx, issue, "due_date"),
        Some(Value::Int(today() + 1)),
        "due date set"
    );

    // Milestone through the palette: Cmd-K, filter, Enter, then pick "Beta".
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("milestone");
    vcx.simulate_keystrokes("enter");
    view.read_with(vcx, |t, _| {
        assert!(matches!(
            t.picker.as_ref().map(|p| &p.kind),
            Some(PickerKind::Milestone)
        ));
    });
    vcx.simulate_keystrokes("down enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.milestone_of_issue(issue), Some(beta))
    });
    vcx.simulate_keystrokes("cmd-z");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.milestone_of_issue(issue), None, "undo unlinks")
    });
    vcx.simulate_keystrokes("cmd-shift-z");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.milestone_of_issue(issue), Some(beta))
    });

    // Back with Cmd-[ closes the issue and lands on the team list.
    vcx.simulate_keystrokes("cmd-[");
    view.read_with(vcx, |t, _| {
        assert!(t.detail.is_none());
        assert_eq!(t.view, team_view);
    });

    // Window state round trip: snapshot, wipe, restore.
    let snap: WindowState = view.update(vcx, |t, cx| {
        t.toggle_favorite(FavKind::Issue, issue, cx);
        t.window_state_snapshot()
    });
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Inbox, window, cx);
        t.nav.favorites.toggle(FavKind::Issue, issue);
        t.restore_window_state(&snap, window, cx);
        assert_eq!(t.view, team_view, "restores the last route");
        assert!(t.nav.favorites.contains(FavKind::Issue, issue));
        t.flush_window_state(); // no-op without persistence, must not panic
    });
    assert!(snap.workspaces.contains_key(&ws.to_string()));

    // Save a view from a filter; it appears in the sidebar list with its scope.
    let vid = view
        .update(vcx, |t, cx| {
            t.apply_filter(|f, _| f.unassigned = true, cx);
            assert!(!t.filter.is_empty());
            t.save_view_as("Unassigned".into(), ViewScope::Personal, cx)
        })
        .expect("view saved");
    view.read_with(vcx, |t, _| {
        let v = t.saved_views_for_sidebar();
        assert!(v.iter().any(|v| v.id == vid && v.mine));
    });
    view.update(vcx, |t, cx| {
        t.filter = Filter::default();
        t.rebuild_query(cx);
    });

    // List -> board -> list with Shift-V.
    vcx.simulate_keystrokes("shift-v");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Board(team)));
    vcx.simulate_keystrokes("shift-v");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Team(team)));

    // Status change with undo / redo.
    let before = field(&fx, issue, "state_id");
    vcx.simulate_keystrokes("s");
    vcx.simulate_keystrokes("down enter");
    let after = field(&fx, issue, "state_id");
    assert_ne!(before, after, "status changed");
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(field(&fx, issue, "state_id"), before, "undo");
    vcx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(field(&fx, issue, "state_id"), after, "redo");
}
