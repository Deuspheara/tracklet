//! Navigation and shell-state flows on `TestAppContext`: back/forward keys, route memory, restore
//! from the persisted state, sidebar toggle, favourites and deep links.
use super::*;
use crate::app::{FavKind, route_key};
use crate::services::window_state::{WindowState, WorkspaceState};

fn eng(fx: &Fixture) -> Uuid {
    let _ = fx;
    Uuid::from_u128(2)
}

#[gpui::test]
fn back_and_forward_with_keys(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let team = view.read_with(vcx, |t, _| t.view.clone());
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Inbox, window, cx);
        t.set_view(View::MyIssues, window, cx);
    });
    view.read_with(vcx, |t, _| {
        assert!(t.nav.history.can_back() && !t.nav.history.can_forward())
    });
    vcx.simulate_keystrokes("cmd-[");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
    vcx.simulate_keystrokes("cmd-[");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, team);
        assert!(!t.nav.history.can_back());
    });
    vcx.simulate_keystrokes("cmd-]");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
    vcx.simulate_keystrokes("cmd-]");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::MyIssues);
        assert!(!t.nav.history.can_forward());
    });
}

#[gpui::test]
fn navigating_after_back_drops_forward_entries(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Inbox, window, cx);
        t.set_view(View::MyIssues, window, cx);
        t.go_back(window, cx);
        assert!(t.nav.history.can_forward());
        t.set_view(View::Projects, window, cx);
        assert!(!t.nav.history.can_forward());
        t.go_back(window, cx);
        assert_eq!(t.view, View::Inbox);
    });
}

#[gpui::test]
fn issue_detail_is_a_history_step(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = fx.issues[1];
    view.update_in(vcx, |t, window, cx| t.open_detail(id, window, cx));
    vcx.run_until_parked();
    view.update_in(vcx, |t, window, cx| {
        t.sync_history();
        assert_eq!(
            t.breadcrumbs().last().map(|c| c.label.clone()),
            Some("ENG-2".into())
        );
        t.go_back(window, cx);
        assert!(t.detail.is_none(), "back closes the issue");
        t.go_forward(window, cx);
        assert_eq!(
            t.detail.as_ref().map(|d| d.id),
            Some(id),
            "forward reopens it"
        );
    });
}

#[gpui::test]
fn cursor_and_filters_survive_a_round_trip_to_another_view(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("j j");
    view.update_in(vcx, |t, window, cx| {
        t.apply_filter(|f, _| f.unassigned = true, cx);
        t.cursor = 2;
        let team = t.view.clone();
        t.set_view(View::Inbox, window, cx);
        assert!(t.filter.is_empty(), "inbox starts clean");
        t.set_view(team, window, cx);
        assert_eq!(t.cursor, 2, "cursor row restored");
        assert!(t.filter.unassigned, "filters restored");
    });
}

#[gpui::test]
fn clicking_the_active_destination_resets_it(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.apply_filter(|f, _| f.unassigned = true, cx);
        let team = t.view.clone();
        t.set_view(team, window, cx);
        assert!(t.filter.is_empty());
    });
}

#[gpui::test]
fn restore_applies_route_sidebar_and_favourites(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let ws = Uuid::from_u128(1);
    let mut s = WindowState {
        sidebar_w: 300.,
        sidebar_collapsed: true,
        ..Default::default()
    };
    let w: &mut WorkspaceState = s.workspace_mut(ws);
    w.last_route = route_key(&View::MyIssues);
    w.favorites.push(crate::services::window_state::Favorite {
        kind: "issue".into(),
        id: fx.issues[0],
    });
    w.favorites_touched = true;
    w.collapsed.push("try".into());
    view.update_in(vcx, |t, window, cx| {
        t.restore_window_state(&s, window, cx);
        assert_eq!(t.view, View::MyIssues);
        assert_eq!(t.nav.sidebar_w, 300.);
        assert!(t.nav.sidebar_collapsed);
        assert!(!t.nav.is_open("try"));
        assert!(t.nav.favorites.contains(FavKind::Issue, fx.issues[0]));
        assert!(!t.nav.history.can_back(), "restoring is not a history step");
        // What we would write back keeps the same values.
        let back = t.window_state_snapshot();
        let w = &back.workspaces[&ws.to_string()];
        assert_eq!(w.last_route, "my");
        assert_eq!(back.sidebar_w, 300.);
        assert_eq!(w.favorites.len(), 1);
    });
}

#[gpui::test]
fn restore_ignores_routes_of_vanished_teams(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let ws = Uuid::from_u128(1);
    let mut s = WindowState::default();
    s.workspace_mut(ws).last_route = format!("team:{}", Uuid::from_u128(999));
    let before = view.read_with(vcx, |t, _| t.view.clone());
    view.update_in(vcx, |t, window, cx| {
        t.restore_window_state(&s, window, cx);
        assert_eq!(t.view, before);
    });
}

#[gpui::test]
fn bracket_toggles_the_sidebar_and_sections_collapse(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("[");
    view.read_with(vcx, |t, _| assert!(t.nav.sidebar_collapsed));
    vcx.simulate_keystrokes("[");
    view.read_with(vcx, |t, _| assert!(!t.nav.sidebar_collapsed));
    view.update(vcx, |t, cx| {
        let team = eng_id(t);
        // The team on screen is open.
        assert!(t.team_folder_open(team));
        t.toggle_team_folder(team, cx);
        assert!(!t.team_folder_open(team));
        t.set_sidebar_width(10_000., cx);
        assert_eq!(t.nav.sidebar_w, 360.);
        t.reset_sidebar_width(cx);
        assert_eq!(t.nav.sidebar_w, 244.);
    });
}

fn eng_id(t: &Tracklet) -> Uuid {
    t.lookup.teams[0].id
}

#[gpui::test]
fn star_an_issue_from_the_detail_and_it_stays_starred(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = fx.issues[0];
    view.update_in(vcx, |t, window, cx| {
        assert_eq!(t.favorite_target(), None, "team lists cannot be starred");
        t.open_detail(id, window, cx);
        assert_eq!(t.favorite_target(), Some((FavKind::Issue, id)));
        t.toggle_favorite_current(cx);
        assert!(t.nav.favorites.contains(FavKind::Issue, id));
        assert!(t.nav.favorites.touched && t.nav.dirty);
        t.toggle_favorite_current(cx);
        assert!(t.nav.favorites.items.is_empty());
    });
}

#[gpui::test]
fn deep_links_open_issues_and_teams(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Inbox, window, cx);
        assert!(t.open_deep_link("tracklet://issue/ENG-2", window, cx));
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(fx.issues[1]));
        assert!(!t.open_deep_link("tracklet://issue/ENG-999", window, cx));
        assert!(!t.open_deep_link("https://nope", window, cx));
        assert!(t.open_deep_link("tracklet://team/eng", window, cx));
        assert_eq!(t.view, View::Team(eng(&fx)));
        assert_eq!(t.link_for_current().as_deref(), Some("tracklet://team/ENG"));
    });
}

#[gpui::test]
fn breadcrumbs_link_to_the_parent_page(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Board(Uuid::from_u128(2)), window, cx);
        let c = t.breadcrumbs();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].label, "Eng");
        assert_eq!(c[1].label, "Board");
    });
}
