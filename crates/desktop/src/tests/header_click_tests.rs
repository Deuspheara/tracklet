//! Every control of every screen header and toolbar, clicked for real: each one must change what
//! the app shows. Also the two things such clicks lead to: a team's saved view lists only that
//! team's issues, and digits pick the numbered rows of pickers and context menus.
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go, teams};
use crate::app::{FavKind, Overlay, PickerKind, RevealSource, Tracklet};
use crate::data::{SettingsPage, View, ViewScope};
use crate::screens::MyTab;
use crate::screens::filters::MenuKind;
use crate::screens::projects::DetailTab;
use gpui::{Entity, TestAppContext, VisualTestContext};
use model::Entity as _;
use model::*;
use uuid::Uuid;

type Check = fn(&Tracklet) -> bool;

/// Which filter-system popup is open.
fn popup(t: &Tracklet) -> &'static str {
    match t.fx.menu.as_ref().map(|m| &m.kind) {
        None => "",
        Some(MenuKind::Filter) => "filter",
        Some(MenuKind::Display) => "display",
        Some(MenuKind::Ctx { .. }) => "context",
        Some(_) => "other",
    }
}

/// What a click can change, as text: two equal fingerprints mean nothing visible happened.
fn fingerprint(t: &Tracklet) -> String {
    let proj = &t.proj;
    format!(
        "{:?} {} {} {:?} {:?} {:?} {:?} {:?} {:?} {} {} {} {} {:?} {} {} {} {}",
        t.view,
        t.overlay == Overlay::None,
        t.filter.to_json(),
        popup(t),
        proj.menu,
        proj.dlg,
        proj.tab,
        proj.zoom,
        t.inbox_ui.menu,
        proj.panel,
        proj.pan,
        t.toasts.len(),
        t.detail.is_some(),
        t.detail.as_ref().map(|d| d.id),
        t.my_ui.tab as u8,
        t.search.tab as u8,
        t.inbox.len(),
        t.settings.dialog.is_some(),
    )
}

/// Go to `page`, click `probe`, and expect `check` (and any visible change at all).
fn press(
    view: &Entity<Tracklet>,
    vcx: &mut VisualTestContext,
    page: &View,
    probe: &str,
    check: Check,
) {
    // Whatever the previous click opened is closed first, by going somewhere else and back.
    view.update_in(vcx, |t, w, cx| {
        t.close_overlay(w, cx);
        t.close_menu(w, cx);
        t.proj.menu = None;
        t.proj.dlg = None;
        t.inbox_ui.menu = None;
        // An earlier click's notice expiring as the next one arrives would leave the count
        // unchanged: each click starts with none, so a notice seen afterwards is its own.
        t.toasts.clear();
    });
    go(view, vcx, View::Gallery);
    go(view, vcx, page.clone());
    settle(view, vcx, false);
    let before = view.read_with(vcx, |t, _| fingerprint(t));
    click(view, vcx, probe);
    view.read_with(vcx, |t, _| {
        assert!(check(t), "{probe} on {page:?}: {}", fingerprint(t));
        assert_ne!(before, fingerprint(t), "{probe} on {page:?} did nothing");
    });
}

#[gpui::test]
fn the_team_list_header_has_no_dead_control(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    let list = View::Team(team);
    press(&view, vcx, &list, "tab-active", |t| {
        t.filter.only_kinds(&[1, 2])
    });
    press(&view, vcx, &list, "team-views", |t| {
        matches!(t.view, View::TeamViews(_))
    });
    press(&view, vcx, &list, "fx-filter-btn", |t| popup(t) == "filter");
    press(&view, vcx, &list, "fx-display-btn", |t| {
        popup(t) == "display"
    });
    // The tabs filter and come back.
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    go(&view, vcx, list.clone());
    click(&view, vcx, "tab-backlog");
    view.read_with(vcx, |t, _| assert!(t.filter.only_kinds(&[0])));
    click(&view, vcx, "tab-all issues");
    view.read_with(vcx, |t, _| assert!(t.filter.is_empty()));
}

#[gpui::test]
fn the_my_issues_header_and_activity_rows_work(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let page = View::MyIssues;
    press(&view, vcx, &page, "fx-filter-btn", |t| popup(t) == "filter");
    press(&view, vcx, &page, "fx-display-btn", |t| {
        popup(t) == "display"
    });
    press(&view, vcx, &page, "tab-created", |t| {
        t.my_ui.tab == MyTab::Created
    });
    // A flat tab offers nothing that would not change it: list or board, but no grouping or
    // ordering.
    view.read_with(vcx, |t, _| {
        let c = t.display_controls();
        assert!(!c.iter().any(|i| [1, 2, 3, 4, 7].contains(i)), "{c:?}");
        assert!(c.contains(&0), "{c:?}");
    });
    // A filter that hides everything can be cleared from the empty list.
    view.update_in(vcx, |t, w, cx| {
        t.close_menu(w, cx);
        t.apply_filter(|f, _| f.text = "no issue says this".into(), cx);
    });
    click(&view, vcx, "empty-clear-filters");
    view.read_with(vcx, |t, _| {
        assert!(t.filter.is_empty() && t.issue_count > 0)
    });
    // A comment on one of my issues puts a row in the timeline.
    let (issue, comment) = view.update(vcx, |t, cx| {
        let me = t.me;
        let issue = t.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .find(|r| r.id_field("assignee_id") == Some(me))
                .map(|r| r.id)
        });
        let issue = issue.expect("an issue of mine");
        let team = t.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.id_field("team_id"))
        });
        let comment = t.sync.with_core(|c| c.new_id());
        let fields = Comment {
            id: comment,
            issue_id: issue,
            team_id: team.unwrap(),
            author_id: me,
            body: Default::default(),
            created_at: i64::MAX / 2,
            parent_id: None,
        };
        t.mutate(
            vec![protocol::Op::Insert {
                model: ModelKind::Comment,
                id: comment,
                fields: fields.to_fields(),
            }],
            cx,
        );
        (issue, comment)
    });
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    click(&view, vcx, "tab-activity");
    view.read_with(vcx, |t, _| assert_eq!(t.my_ui.tab, MyTab::Activity));
    click(&view, vcx, "activity-0");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(issue));
        let asked = t.nav.links.reveal.map(|r| r.source);
        assert!(
            matches!(asked, Some(RevealSource::Comment(c)) if c == comment),
            "scrolls to the comment"
        );
    });
}

#[gpui::test]
fn project_and_cycle_headers_have_no_dead_control(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    let (project, cycle, cycle_team) = view.read_with(vcx, |t, _| {
        let c = &t.lookup.cycles[0];
        (t.lookup.projects[0].id, c.id, c.team)
    });
    let all = View::Projects;
    press(&view, vcx, &all, &format!("proj-tab-{team}"), |t| {
        matches!(t.view, View::TeamProjects(_))
    });
    press(&view, vcx, &all, "proj-link", |t| !t.toasts.is_empty());
    press(&view, vcx, &all, "add-project", |t| t.proj.dlg.is_some());
    press(&view, vcx, &all, "proj-filter", |t| t.proj.menu.is_some());
    press(&view, vcx, &all, "proj-display", |t| t.proj.menu.is_some());
    let one = View::Project(project);
    press(&view, vcx, &one, "pd-more", |t| t.proj.dlg.is_some());
    press(&view, vcx, &one, "pd-updates", |t| t.proj.dlg.is_some());
    press(&view, vcx, &one, "pd-link", |t| !t.toasts.is_empty());
    press(&view, vcx, &one, "pd-panel", |t| !t.proj.panel);
    view.update(vcx, |t, _| t.proj.panel = true);
    press(&view, vcx, &one, "tab-issues", |t| {
        t.proj.tab == DetailTab::Issues
    });
    view.update(vcx, |t, _| t.proj.tab = DetailTab::Overview);
    press(&view, vcx, &one, "pd-tab-milestones", |t| {
        t.proj.tab == DetailTab::Milestones
    });
    let cycles = View::Cycles;
    press(&view, vcx, &cycles, &format!("cyc-tab-{cycle_team}"), |t| {
        matches!(t.view, View::TeamCycles(_))
    });
    press(&view, vcx, &cycles, "new-cycle", |t| t.proj.dlg.is_some());
    press(&view, vcx, &cycles, "cycle-automation", |t| {
        t.proj.dlg.is_some()
    });
    let one = View::Cycle(cycle);
    press(&view, vcx, &one, "cyc-add", |t| t.proj.dlg.is_some());
    press(&view, vcx, &one, "cyc-roll", |t| {
        t.proj.dlg.is_some() || !t.toasts.is_empty()
    });
    press(&view, vcx, &one, "cyc-edit", |t| t.proj.dlg.is_some());
    press(&view, vcx, &one, "cyc-panel", |t| !t.proj.panel);
}

#[gpui::test]
fn views_inbox_search_and_issue_headers_have_no_dead_control(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    let views = View::Views;
    press(&view, vcx, &views, &format!("views-tab-{team}"), |t| {
        matches!(t.view, View::TeamViews(_))
    });
    press(&view, vcx, &views, "new-view", |t| t.proj.dlg.is_some());
    let inbox = View::Inbox;
    for button in ["inbox-more", "inbox-filter", "inbox-display"] {
        press(&view, vcx, &inbox, button, |t| t.inbox_ui.menu.is_some());
    }
    // The open issue's top bar.
    let list = View::Team(team);
    go(&view, vcx, list.clone());
    let second = view.read_with(vcx, |t, _| t.query.ids()[1]);
    view.update_in(vcx, |t, w, cx| {
        t.cursor = 1;
        t.open_detail(second, w, cx)
    });
    settle(&view, vcx, false);
    click(&view, vcx, "next-issue");
    view.read_with(vcx, |t, _| {
        assert_ne!(t.detail.as_ref().map(|d| d.id), Some(second))
    });
    click(&view, vcx, "prev-issue");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(second))
    });
    click(&view, vcx, "issue-more");
    view.read_with(vcx, |t, _| assert_eq!(popup(t), "context"));
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    settle(&view, vcx, false);
    click(&view, vcx, "close-detail");
    view.read_with(vcx, |t, _| assert!(t.detail.is_none()));
}

#[gpui::test]
fn search_settings_preview_rail_and_sidebar_buttons_work(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    let list = View::Team(team);
    press(&view, vcx, &list, "search-btn", |t| t.view == View::Search);
    press(&view, vcx, &list, "new-issue", |t| {
        t.overlay == Overlay::Create
    });
    let search = View::Search;
    press(&view, vcx, &search, "search-tab-2", |t| {
        t.search.tab as u8 == 2
    });
    view.update(vcx, |t, _| t.search.tab = Default::default());
    go(&view, vcx, search);
    click(&view, vcx, "search-filter-btn");
    view.read_with(vcx, |t, _| assert!(t.search.filter_menu));
    view.update(vcx, |t, _| t.search.filter_menu = false);
    // Projects timeline toolbar.
    view.update(vcx, |t, _| {
        t.proj.mode = crate::screens::projects::ProjMode::Timeline;
        t.proj.pan = 120.;
    });
    press(&view, vcx, &View::Projects, "proj-today", |t| {
        t.proj.pan == 0.
    });
    press(&view, vcx, &View::Projects, "proj-zoom", |t| {
        t.proj.menu.is_some()
    });
    // Settings page toolbars.
    let members = View::Settings(SettingsPage::Members);
    press(&view, vcx, &members, "member-invite", |t| {
        t.settings.dialog.is_some()
    });
    view.update(vcx, |t, _| t.settings.dialog = None);
    press(&view, vcx, &members, "member-export", |t| {
        !t.toasts.is_empty()
    });
    for (page, button) in [
        (SettingsPage::Labels, "label-new"),
        (SettingsPage::Teams, "team-new"),
        (SettingsPage::Tokens, "token-new"),
    ] {
        press(&view, vcx, &View::Settings(page), button, |t| {
            t.settings.dialog.is_some()
        });
        view.update(vcx, |t, _| t.settings.dialog = None);
    }
    // The properties rail of an open issue: every row opens its picker.
    go(&view, vcx, list);
    let issue = listed(&view, vcx)[0];
    view.update_in(vcx, |t, w, cx| t.open_detail(issue, w, cx));
    settle(&view, vcx, false);
    for row in [
        "prop-status",
        "prop-priority",
        "prop-assignee",
        "prop-labels",
        "prop-project",
        "prop-cycle",
        "prop-due",
        "prop-estimate",
    ] {
        click(&view, vcx, row);
        view.read_with(vcx, |t, _| assert!(t.picker.is_some(), "{row}"));
        view.update_in(vcx, |t, w, cx| t.close_overlay(w, cx));
        settle(&view, vcx, false);
    }
}

#[gpui::test]
fn the_inbox_preview_buttons_work(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Inbox);
    let (note, issue) = view.read_with(vcx, |t, _| {
        let n = t.inbox[0];
        (n, t.inbox_issue_of(n).expect("an issue behind it"))
    });
    view.update(vcx, |t, cx| {
        t.inbox_ui.sel = Some(note);
        cx.notify();
    });
    settle(&view, vcx, false);
    let starred = |t: &Tracklet| t.nav.favorites.contains(FavKind::Issue, issue);
    click(&view, vcx, "pv-star");
    view.read_with(vcx, |t, _| assert!(starred(t)));
    let was = view.read_with(vcx, |t, _| t.is_subscribed(issue));
    click(&view, vcx, "pv-mute");
    view.read_with(vcx, |t, _| assert_ne!(t.is_subscribed(issue), was));
    click(&view, vcx, "pv-mute");
    for copy in ["pv-link", "pv-copy", "pv-branch"] {
        let before = view.read_with(vcx, |t, _| t.toasts.len());
        click(&view, vcx, copy);
        view.read_with(vcx, |t, _| assert!(t.toasts.len() > before, "{copy}"));
    }
    click(&view, vcx, "pv-more");
    view.read_with(vcx, |t, _| assert_eq!(popup(t), "context"));
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    settle(&view, vcx, false);
    click(&view, vcx, "pv-snooze");
    view.read_with(vcx, |t, _| assert!(t.inbox_ui.menu.is_some()));
    view.update(vcx, |t, _| t.inbox_ui.menu = None);
    settle(&view, vcx, false);
    click(&view, vcx, "pv-done");
    view.read_with(vcx, |t, _| assert!(!t.inbox.contains(&note), "archived"));
}

/// The issue ids of the list showing.
fn listed(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| t.query.ids().to_vec())
}

fn team_of(t: &Tracklet, issue: Uuid) -> Option<Uuid> {
    t.sync.read(|c| {
        c.pool
            .get(ModelKind::Issue, issue)
            .and_then(|r| r.id_field("team_id"))
    })
}

#[gpui::test]
fn a_teams_saved_view_lists_only_that_teams_issues(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let teams = teams(&view, vcx);
    // A view without any filter chip, once per scope, saved from the second team's list.
    go(&view, vcx, View::Team(teams[1]));
    let (team_view, shared) = view.update(vcx, |t, cx| {
        (
            t.save_view_as("Ours".into(), ViewScope::Team, cx).unwrap(),
            t.save_view_as("Everyone".into(), ViewScope::Workspace, cx)
                .unwrap(),
        )
    });
    settle(&view, vcx, false);
    go(&view, vcx, View::Team(teams[0]));
    go(&view, vcx, View::Saved(shared));
    let everything = listed(&view, vcx);
    go(&view, vcx, View::Saved(team_view));
    let ours = listed(&view, vcx);
    assert!(!ours.is_empty() && ours.len() < everything.len());
    view.read_with(vcx, |t, _| {
        assert!(ours.iter().all(|i| team_of(t, *i) == Some(teams[1])));
        assert_eq!(t.current_team(), Some(teams[1]), "new issues follow it");
    });
    // Re-scoping it to the workspace shows the rest again.
    view.update(vcx, |t, cx| {
        t.update_saved_view(team_view, "Ours".into(), ViewScope::Workspace, cx)
    });
    settle(&view, vcx, false);
    assert_eq!(listed(&view, vcx).len(), everything.len());
}

fn keys(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    settle(view, vcx, false);
}

fn field(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, id: Uuid, f: &str) -> Value {
    view.read_with(vcx, |t, _| {
        t.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .and_then(|r| r.get(f).cloned())
                .unwrap_or(Value::Null)
        })
    })
}

#[gpui::test]
fn digits_pick_numbered_rows_in_the_issue_pickers(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    go(&view, vcx, View::Team(team));
    let issue = listed(&view, vcx)[0];
    view.update_in(vcx, |t, w, cx| t.open_detail(issue, w, cx));
    settle(&view, vcx, false);
    let states = view.read_with(vcx, |t, _| t.lookup.states_by_team[&team].clone());
    // The status picker of the properties rail: `4` is the fourth status.
    click(&view, vcx, "prop-status");
    view.read_with(vcx, |t, _| {
        assert!(matches!(
            t.picker.as_ref().map(|p| &p.kind),
            Some(PickerKind::Status)
        ))
    });
    vcx.simulate_input("4");
    settle(&view, vcx, false);
    assert_eq!(field(&view, vcx, issue, "state_id"), Value::Id(states[3]));
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    // Priority numbers are the priorities themselves.
    keys(&view, vcx, "p");
    vcx.simulate_input("1");
    settle(&view, vcx, false);
    assert_eq!(field(&view, vcx, issue, "priority"), Value::Int(1));
    // After a letter, digits search.
    keys(&view, vcx, "s");
    vcx.simulate_input("o");
    vcx.simulate_input("2");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        let p = t.picker.as_ref().expect("still open");
        assert_eq!(p.query, "o2");
    });
    keys(&view, vcx, "escape");
    // A picker without numbers takes digits as search text.
    keys(&view, vcx, "shift-p");
    if view.read_with(vcx, |t, _| t.picker.is_some()) {
        vcx.simulate_input("3");
        settle(&view, vcx, false);
        view.read_with(vcx, |t, _| {
            assert_eq!(t.picker.as_ref().unwrap().query, "3")
        });
    }
    assert_eq!(field(&view, vcx, issue, "state_id"), Value::Id(states[3]));
}
