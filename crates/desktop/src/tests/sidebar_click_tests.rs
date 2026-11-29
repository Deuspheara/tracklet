//! Real clicks on the sidebar: every row goes where it says, from any view, and lights up.
//! Also the helpers (`click`, `spot`) the other navigation click tests use.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::{FavKind, Tracklet};
use crate::data::{SettingsPage, View};
use crate::screens::NavSpot;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use uuid::Uuid;

/// Click the middle of the element recorded under `probe`, as a pointer would.
pub(super) fn click(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, probe: &str) {
    // Aim at settled layout: a section still folding would move the row under the pointer.
    ui::motion::force_reduce_motion();
    settle(view, vcx, false);
    let b = vcx
        .update(|_, cx| ui::bounds_of(cx, probe))
        .unwrap_or_else(|| panic!("{probe} is not on screen"));
    vcx.simulate_click(b.center(), Modifiers::default());
    settle(view, vcx, false);
}

pub(super) fn teams(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| t.lookup.teams.iter().map(|x| x.id).collect())
}

pub(super) fn go(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, v: View) {
    view.update_in(vcx, |t, w, cx| t.set_view(v, w, cx));
    settle(view, vcx, false);
}

/// Open every team folder, as someone who opened them did: their rows can then be clicked
/// from any page.
pub(super) fn open_team_folders(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) {
    view.update(vcx, |t, cx| {
        for team in t.lookup.teams.clone().iter() {
            let key = crate::app::team_folder_key(team.id);
            t.nav.set_folder(&key, true);
        }
        cx.notify();
    });
}

/// The view showing and the sidebar row lit for it.
fn at(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> (View, Option<NavSpot>) {
    view.read_with(vcx, |t, _| (t.view.clone(), t.active_spot()))
}

#[gpui::test]
fn every_team_row_goes_to_that_teams_page_from_any_view(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 940.));
    let teams = teams(&view, vcx);
    assert!(teams.len() >= 2, "needs two teams");
    open_team_folders(&view, vcx);
    for &from in &teams {
        for &to in &teams {
            for (row, want, spot) in [
                ("nav-team", View::Team(to), NavSpot::TeamIssues(to)),
                (
                    "nav-team-cycles",
                    View::TeamCycles(to),
                    NavSpot::TeamCycles(to),
                ),
                (
                    "nav-team-projects",
                    View::TeamProjects(to),
                    NavSpot::TeamProjects(to),
                ),
                (
                    "nav-team-views",
                    View::TeamViews(to),
                    NavSpot::TeamViews(to),
                ),
            ] {
                go(&view, vcx, View::TeamViews(from));
                click(&view, vcx, &format!("{row}:{to}"));
                assert_eq!(
                    at(&view, vcx),
                    (want, Some(spot)),
                    "{row} of {to} from {from}"
                );
            }
        }
    }
}

#[gpui::test]
fn every_workspace_row_goes_where_it_says(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    for (row, want, spot) in [
        ("nav-inbox", View::Inbox, NavSpot::Inbox),
        ("nav-my", View::MyIssues, NavSpot::MyIssues),
        ("nav-agent", View::Agent(None), NavSpot::Agent),
        ("nav-initiatives", View::Initiatives, NavSpot::Initiatives),
        ("nav-projects", View::Projects, NavSpot::Projects),
        ("nav-views", View::Views, NavSpot::Views),
        (
            "nav-members",
            View::Settings(SettingsPage::Members),
            NavSpot::Members,
        ),
    ] {
        go(&view, vcx, View::Board(team));
        click(&view, vcx, row);
        assert_eq!(at(&view, vcx), (want, Some(spot)), "{row}");
    }
}

#[gpui::test]
fn more_is_a_menu_and_leads_to_all_cycles(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    click(&view, vcx, "nav-more");
    view.read_with(vcx, |t, _| assert!(t.nav.more_menu, "the menu opens"));
    click(&view, vcx, "more-cycles");
    view.read_with(vcx, |t, _| assert!(!t.nav.more_menu));
    assert_eq!(at(&view, vcx), (View::Cycles, Some(NavSpot::More)));
    // Keyboard: Escape closes without going anywhere.
    click(&view, vcx, "nav-more");
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| {
        assert!(!t.nav.more_menu && t.view == View::Cycles)
    });
}

#[gpui::test]
fn section_headers_and_team_folders_fold(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    for key in ["workspace", "teams"] {
        for open in [false, true] {
            click(&view, vcx, &format!("section:{key}"));
            view.read_with(vcx, |t, _| assert_eq!(t.nav.is_open(key), open, "{key}"));
        }
    }
    go(&view, vcx, View::TeamProjects(team));
    click(&view, vcx, &format!("nav-team-folder:{team}"));
    assert_eq!(at(&view, vcx).1, Some(NavSpot::TeamFolder(team)));
    click(&view, vcx, &format!("nav-team-folder:{team}"));
    assert_eq!(at(&view, vcx).1, Some(NavSpot::TeamProjects(team)));
}

#[gpui::test]
fn a_team_folder_is_closed_until_used_or_opened(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let teams = teams(&view, vcx);
    let (here, other) = (teams[0], teams[1]);
    let open = |view: &Entity<Tracklet>, vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| {
            (t.team_folder_open(here), t.team_folder_open(other))
        })
    };
    go(&view, vcx, View::Inbox);
    assert_eq!(open(&view, vcx), (false, false), "no team is in use");
    go(&view, vcx, View::TeamCycles(here));
    assert_eq!(open(&view, vcx), (true, false), "the team on screen");
    go(&view, vcx, View::Inbox);
    assert_eq!(open(&view, vcx), (false, false), "and only while it is");
    // A queue that waits opens its folder.
    view.update(vcx, |t, cx| {
        t.set_triage_rule(other, |r| r.enabled = true, cx);
        let issue = t.sync.read(|c| {
            c.pool
                .by_index(model::ModelKind::Issue, "team_id", other)
                .map(|r| r.id)
                .next()
        });
        let issue = issue.expect("an issue");
        let row = model::IssueTriage {
            id: model::issue_triage_id(issue),
            team_id: other,
            issue_id: issue,
            snoozed_until: None,
        };
        t.mutate(
            vec![protocol::Op::Insert {
                model: model::ModelKind::IssueTriage,
                id: row.id,
                fields: model::Entity::to_fields(&row),
            }],
            cx,
        );
    });
    settle(&view, vcx, true);
    assert_eq!(open(&view, vcx), (false, true), "triage waiting");
    // What the person chose holds, whatever the default, and is what is saved.
    click(&view, vcx, &format!("nav-team-folder:{here}"));
    click(&view, vcx, &format!("nav-team-folder:{other}"));
    assert_eq!(open(&view, vcx), (true, false));
    go(&view, vcx, View::TeamCycles(other));
    assert_eq!(open(&view, vcx), (true, false));
    view.read_with(vcx, |t, _| {
        let saved = t.window_state_snapshot();
        let ws = &saved.workspaces[&t.workspace_id().to_string()];
        assert_eq!(ws.opened, [format!("team:{here}")]);
        assert_eq!(ws.collapsed, [format!("team:{other}")]);
    });
}

#[gpui::test]
fn invite_people_opens_the_invite_dialog(cx: &mut TestAppContext) {
    let _g = serial();
    // Tall enough for the whole sidebar, whose last row this is.
    let (_fx, view, vcx) = boot_scene(cx, (1440., 990.));
    click(&view, vcx, "nav-invite");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Settings(SettingsPage::Members));
        assert!(t.settings.dialog.is_some(), "the invite dialog is open");
    });
}

#[gpui::test]
fn back_to_app_returns_to_the_page_you_came_from(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[1];
    go(&view, vcx, View::TeamProjects(team));
    click(&view, vcx, "nav-members");
    go(&view, vcx, View::Settings(SettingsPage::Labels));
    click(&view, vcx, "settings-back");
    assert_eq!(at(&view, vcx).0, View::TeamProjects(team));
}

#[gpui::test]
fn the_lit_row_follows_projects_cycles_and_views(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    let (project, cycle, cycle_team) = view.read_with(vcx, |t, _| {
        // A project that is not one of the two default favourites.
        let p = t
            .lookup
            .projects
            .iter()
            .skip(2)
            .find(|p| t.project_in_team(p.id, team))
            .or_else(|| t.lookup.projects.get(2))
            .expect("a third project")
            .id;
        let c = &t.lookup.cycles[0];
        (p, c.id, c.team)
    });
    go(&view, vcx, View::Projects);
    go(&view, vcx, View::Project(project));
    assert_eq!(at(&view, vcx).1, Some(NavSpot::Projects));
    go(&view, vcx, View::TeamProjects(team));
    go(&view, vcx, View::Project(project));
    assert_eq!(at(&view, vcx).1, Some(NavSpot::TeamProjects(team)));
    go(&view, vcx, View::Cycle(cycle));
    assert_eq!(at(&view, vcx).1, Some(NavSpot::TeamCycles(cycle_team)));
    // A starred project is lit in Favorites, nowhere else.
    view.update(vcx, |t, cx| {
        t.toggle_favorite(FavKind::Project, project, cx)
    });
    go(&view, vcx, View::Project(project));
    assert_eq!(at(&view, vcx).1, Some(NavSpot::Favorite(project)));
}

#[gpui::test]
fn every_font_size_segment_responds(cx: &mut TestAppContext) {
    // "Small" and "Large" once shared an element id, so their clicks were dropped.
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Settings(SettingsPage::Preferences));
    for size in ["small", "large", "default"] {
        click(&view, vcx, &format!("pref-font-{size}"));
        view.read_with(vcx, |t, _| assert_eq!(t.settings.prefs.font, size));
    }
}

#[gpui::test]
fn the_workspace_name_opens_the_switcher(cx: &mut TestAppContext) {
    let _g = serial();
    // Opening the switcher fetches the workspace list on the API thread.
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    // Where the name is drawn, not wherever the button reports itself.
    vcx.simulate_click(
        gpui::point(gpui::px(60.), gpui::px(ui::metrics::TITLE_BAR_H + 22.)),
        Modifiers::default(),
    );
    settle(&view, vcx, false);
    assert!(
        view.read_with(vcx, |t, _| t.nav.ws_menu),
        "a click on the name"
    );
}

#[gpui::test]
fn the_properties_rail_is_dragged_wider_and_double_clicked_back(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let project = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    go(&view, vcx, View::Project(project));
    let width = |view: &Entity<Tracklet>, vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| t.nav.rail_w)
    };
    let usual = width(&view, vcx);
    let handle = vcx
        .update(|_, cx| ui::bounds_of(cx, "rail-resize"))
        .expect("the handle")
        .center();
    let to = gpui::point(handle.x - gpui::px(80.), handle.y);
    let left = gpui::MouseButton::Left;
    vcx.simulate_mouse_down(handle, left, Modifiers::default());
    settle(&view, vcx, false);
    vcx.simulate_mouse_move(to, Some(left), Modifiers::default());
    vcx.simulate_mouse_up(to, left, Modifiers::default());
    settle(&view, vcx, false);
    assert_eq!(width(&view, vcx), usual + 80.);
    // Two presses in a row put the usual width back.
    let handle = vcx
        .update(|_, cx| ui::bounds_of(cx, "rail-resize"))
        .expect("the handle")
        .center();
    vcx.simulate_event(gpui::MouseDownEvent {
        position: handle,
        button: left,
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    settle(&view, vcx, false);
    assert_eq!(width(&view, vcx), usual);
}
