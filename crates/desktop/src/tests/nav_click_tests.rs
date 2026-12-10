//! Moving between pages with real clicks and keys: nav bar, breadcrumbs and the project switcher,
//! previous / next, list / board, header tabs, the views page, buttons that used to do nothing,
//! and the new routes in history, saved window state, links and the palette.
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go, open_team_folders, teams};
use crate::app::{FavKind, PaletteCmd, Tracklet};
use crate::data::{View, ViewScope};
use gpui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};
use uuid::Uuid;

fn view_of(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> View {
    view.read_with(vcx, |t, _| t.view.clone())
}

fn keys(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    settle(view, vcx, false);
}

/// Ids of the projects in switcher order.
fn project_order(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| {
        t.switch_siblings(crate::app::GoKind::Project)
            .into_iter()
            .filter_map(|p| match p.0 {
                View::Project(id) => Some(id),
                _ => None,
            })
            .collect()
    })
}

#[gpui::test]
fn the_project_name_in_the_breadcrumbs_switches_projects(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Projects);
    let order = project_order(&view, vcx);
    let target = *order.last().unwrap();
    let name = view.read_with(vcx, |t, _| {
        let p = t.lookup.projects.iter().find(|p| p.id == target);
        p.unwrap().name.clone()
    });
    go(&view, vcx, View::Project(order[0]));
    click(&view, vcx, "crumb-1");
    view.read_with(vcx, |t, _| {
        assert!(t.picker.is_some(), "the switcher opens")
    });
    // Type to search, Enter to go.
    vcx.simulate_input(&name);
    settle(&view, vcx, false);
    keys(&view, vcx, "enter");
    assert_eq!(view_of(&view, vcx), View::Project(target));
    view.read_with(vcx, |t, _| assert!(t.picker.is_none()));
    // Escape closes it and stays.
    keys(&view, vcx, "o p");
    view.read_with(vcx, |t, _| assert!(t.picker.is_some(), "O P opens it too"));
    keys(&view, vcx, "escape");
    assert_eq!(view_of(&view, vcx), View::Project(target));
}

#[gpui::test]
fn previous_and_next_walk_projects_by_button_and_key(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Projects);
    let order = project_order(&view, vcx);
    go(&view, vcx, View::Project(order[0]));
    click(&view, vcx, "nav-next-sibling");
    assert_eq!(view_of(&view, vcx), View::Project(order[1]));
    click(&view, vcx, "nav-prev-sibling");
    assert_eq!(view_of(&view, vcx), View::Project(order[0]));
    keys(&view, vcx, "alt-up");
    assert_eq!(view_of(&view, vcx), View::Project(*order.last().unwrap()));
    keys(&view, vcx, "alt-down");
    assert_eq!(view_of(&view, vcx), View::Project(order[0]));
}

#[gpui::test]
fn previous_and_next_stay_on_the_same_team_page(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let teams = teams(&view, vcx);
    go(&view, vcx, View::TeamCycles(teams[0]));
    keys(&view, vcx, "alt-down");
    assert_eq!(view_of(&view, vcx), View::TeamCycles(teams[1]));
    go(&view, vcx, View::Board(teams[1]));
    go(&view, vcx, View::Team(teams[0]));
    keys(&view, vcx, "alt-down");
    assert_eq!(view_of(&view, vcx), View::Board(teams[1]), "its own layout");
}

/// Choose the list or the board in the display options, and close them.
fn lay_out(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, which: &str) {
    click(view, vcx, "fx-display-btn");
    click(view, vcx, which);
    view.update_in(vcx, |t, w, cx| t.close_menu(w, cx));
    settle(view, vcx, false);
}

#[gpui::test]
fn list_or_board_is_remembered_per_team(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let teams = teams(&view, vcx);
    let (a, b) = (teams[0], teams[1]);
    open_team_folders(&view, vcx);
    go(&view, vcx, View::Team(a));
    lay_out(&view, vcx, "fx-mode-board");
    assert_eq!(view_of(&view, vcx), View::Board(a));
    click(&view, vcx, &format!("nav-team:{b}"));
    assert_eq!(view_of(&view, vcx), View::Team(b), "the other team's list");
    click(&view, vcx, &format!("nav-team:{a}"));
    assert_eq!(view_of(&view, vcx), View::Board(a), "back on its board");
    lay_out(&view, vcx, "fx-mode-list");
    click(&view, vcx, &format!("nav-team:{b}"));
    click(&view, vcx, &format!("nav-team:{a}"));
    assert_eq!(view_of(&view, vcx), View::Team(a));
    // The choice is part of the saved window state.
    lay_out(&view, vcx, "fx-mode-board");
    let saved = view.update(vcx, |t, _| {
        let s = t.window_state_snapshot();
        s.workspaces[&t.workspace_id().to_string()].clone()
    });
    assert!(saved.board_teams.contains(&a) && !saved.board_teams.contains(&b));
}

#[gpui::test]
fn the_nav_bar_goes_back_forward_up_and_hides_the_sidebar(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    go(&view, vcx, View::Inbox);
    go(&view, vcx, View::TeamProjects(team));
    click(&view, vcx, "nav-back");
    assert_eq!(view_of(&view, vcx), View::Inbox);
    click(&view, vcx, "nav-forward");
    assert_eq!(view_of(&view, vcx), View::TeamProjects(team));
    // The team crumb leads to the team.
    click(&view, vcx, "crumb-0");
    assert_eq!(view_of(&view, vcx), View::Team(team));
    click(&view, vcx, "sidebar-toggle");
    view.read_with(vcx, |t, _| assert!(t.nav.sidebar_collapsed));
    click(&view, vcx, "sidebar-toggle");
    view.read_with(vcx, |t, _| assert!(!t.nav.sidebar_collapsed));
}

#[gpui::test]
fn page_tabs_switch_between_the_workspace_and_teams(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[1];
    go(&view, vcx, View::Projects);
    click(&view, vcx, &format!("proj-tab-{team}"));
    assert_eq!(view_of(&view, vcx), View::TeamProjects(team));
    click(&view, vcx, "proj-tab-all");
    assert_eq!(view_of(&view, vcx), View::Projects);
    go(&view, vcx, View::Cycles);
    click(&view, vcx, &format!("cyc-tab-{team}"));
    assert_eq!(view_of(&view, vcx), View::TeamCycles(team));
    click(&view, vcx, "cyc-all");
    assert_eq!(view_of(&view, vcx), View::Cycles);
    go(&view, vcx, View::Views);
    click(&view, vcx, &format!("views-tab-{team}"));
    assert_eq!(view_of(&view, vcx), View::TeamViews(team));
    click(&view, vcx, "views-tab-all");
    assert_eq!(view_of(&view, vcx), View::Views);
}

#[gpui::test]
fn a_view_is_created_opened_starred_and_deleted_from_the_views_page(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    go(&view, vcx, View::TeamViews(team));
    click(&view, vcx, "empty-new-view");
    vcx.simulate_input("Triage");
    settle(&view, vcx, false);
    keys(&view, vcx, "enter");
    let View::Saved(id) = view_of(&view, vcx) else {
        panic!("the new view opens");
    };
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view_team(id), Some(team), "it belongs to the team");
        let v = t.saved_views_for_sidebar();
        assert!(v.iter().any(|v| v.id == id && v.scope == ViewScope::Team));
    });
    go(&view, vcx, View::Views);
    click(&view, vcx, &format!("view-star:{id}"));
    view.read_with(vcx, |t, _| {
        assert!(t.nav.favorites.contains(FavKind::View, id));
        assert_eq!(t.view, View::Views, "starring does not open the view");
    });
    click(&view, vcx, &format!("view-more:{id}"));
    view.read_with(vcx, |t, _| assert!(t.nav.entity_menu.is_some()));
    // Open, Rename, Share, Duplicate, Favorite, Delete: End is Delete.
    keys(&view, vcx, "end enter");
    view.read_with(vcx, |t, _| {
        assert!(t.saved_views_for_sidebar().iter().all(|v| v.id != id));
        assert_eq!(t.view, View::Views);
    });
    click(&view, vcx, "new-view");
    view.read_with(vcx, |t, _| assert!(t.proj.dlg.is_some()));
}

#[gpui::test]
fn a_view_row_opens_the_view(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let id = view
        .update(vcx, |t, cx| {
            t.save_view_as("Mine".into(), ViewScope::Personal, cx)
        })
        .unwrap();
    view.update(vcx, |t, cx| t.on_data(cx));
    go(&view, vcx, View::Views);
    click(&view, vcx, &format!("view-row:{id}"));
    assert_eq!(view_of(&view, vcx), View::Saved(id));
}

#[gpui::test]
fn new_pages_survive_history_links_and_the_palette(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let team = teams(&view, vcx)[0];
    for page in [
        View::Initiatives,
        View::Projects,
        View::Cycles,
        View::Views,
        View::TeamProjects(team),
        View::TeamCycles(team),
        View::TeamViews(team),
    ] {
        go(&view, vcx, page.clone());
        let link = view.read_with(vcx, |t, _| t.link_for_current()).unwrap();
        go(&view, vcx, View::Inbox);
        view.update_in(vcx, |t, w, cx| assert!(t.open_deep_link(&link, w, cx)));
        assert_eq!(view_of(&view, vcx), page, "{link}");
        // Restored from the saved window state.
        let state = view.update(vcx, |t, _| t.window_state_snapshot());
        go(&view, vcx, View::Inbox);
        view.update_in(vcx, |t, w, cx| t.restore_window_state(&state, w, cx));
        assert_eq!(view_of(&view, vcx), page);
    }
    let pages = view.read_with(vcx, |t, _| {
        let planning = t.lookup.initiatives.len() + t.lookup.projects.len();
        planning + t.lookup.cycles.len() + t.lookup.teams.len() * 6
    });
    view.update_in(vcx, |t, w, cx| {
        let mut listed = vec![];
        t.page_palette_items(&mut |label, _, cmd| {
            if matches!(cmd, PaletteCmd::Goto(_)) {
                listed.push((label.to_string(), cmd));
            }
        });
        assert_eq!(listed.len(), pages + t.lookup.views.len());
        t.open_palette(w, cx);
    });
    let name = view.read_with(vcx, |t, _| t.lookup.teams[1].name.clone());
    vcx.simulate_input(&format!("Go to {name} projects"));
    settle(&view, vcx, false);
    keys(&view, vcx, "enter");
    let second = teams(&view, vcx)[1];
    assert_eq!(view_of(&view, vcx), View::TeamProjects(second));
}

#[gpui::test]
fn copy_link_buttons_copy(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Projects);
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    click(&view, vcx, "proj-link");
    let copied = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("tracklet://page/projects"));
}

#[gpui::test]
fn the_search_filter_button_adds_an_operator(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    click(&view, vcx, "search-btn");
    click(&view, vcx, "search-filter-btn");
    click(&view, vcx, "assignee:me");
    view.read_with(vcx, |t, cx| {
        assert_eq!(t.search.input.read(cx).text(), "assignee:me");
        assert!(!t.search.filter_menu);
    });
}

#[gpui::test]
fn the_inbox_preview_buttons_act_on_its_issue(cx: &mut TestAppContext) {
    let _g = serial();
    // Tall enough for the composer under the preview: clicks only reach what is on screen.
    let (_fx, view, vcx) = boot_scene(cx, (1440., 940.));
    go(&view, vcx, View::Inbox);
    let issue = view.update(vcx, |t, cx| {
        let n = t.inbox[0];
        t.inbox_ui.sel = Some(n);
        cx.notify();
        t.sync
            .read(|c| {
                c.pool
                    .get(model::ModelKind::Notification, n)
                    .and_then(|r| r.id_field("issue_id"))
            })
            .unwrap()
    });
    click(&view, vcx, "pv-star");
    view.read_with(vcx, |t, _| {
        assert!(t.nav.favorites.contains(FavKind::Issue, issue))
    });
    let before = view.read_with(vcx, |t, _| t.is_subscribed(issue));
    click(&view, vcx, "pv-mute");
    view.read_with(vcx, |t, _| assert_ne!(t.is_subscribed(issue), before));
    click(&view, vcx, "pv-link");
    let copied = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert!(copied.is_some_and(|c| c.contains("issue")));
    click(&view, vcx, "pv-more");
    view.read_with(vcx, |t, _| assert!(t.fx.menu.is_some(), "the issue menu"));
    keys(&view, vcx, "escape");
    click(&view, vcx, "pv-composer");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(issue))
    });
}

#[gpui::test]
fn search_finds_documents_by_title_and_body(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let id = view.update_in(vcx, |t, w, cx| {
        let home = crate::app::DocHome {
            team: t.lookup.teams.first().map(|x| x.id),
            project: None,
            issue: None,
        };
        t.create_document(home, None, w, cx);
        let id = t.doc.as_ref().map(|d| d.id).expect("a new document");
        t.mutate(
            vec![protocol::Op::Update {
                model: model::ModelKind::Document,
                id,
                fields: model::Fields::from([(
                    "title".to_string(),
                    model::Value::Str("Zanzibar notes".into()),
                )]),
            }],
            cx,
        );
        t.mutate(
            vec![protocol::Op::LoroUpdate {
                model: model::ModelKind::Document,
                id,
                field: "content".into(),
                update: model::richtext::from_plain("Intro\nThe quokka ships on Friday."),
            }],
            cx,
        );
        id
    });
    settle(&view, vcx, false);
    click(&view, vcx, "search-btn");
    click(&view, vcx, "search-tab-3");
    for (typed, line) in [
        ("zanzibar", None),
        ("QUOKKA", Some("The quokka ships on Friday.")),
    ] {
        view.update(vcx, |t, cx| {
            t.search.input.update(cx, |i, cx| i.set_text(typed, cx));
            t.search_run(cx);
        });
        view.read_with(vcx, |t, _| {
            assert_eq!(t.search.hits, vec![crate::screens::Hit::Document(id)]);
            assert_eq!(t.search.snippets.get(&id).map(|s| s.as_ref()), line);
        });
    }
    view.update_in(vcx, |t, w, cx| {
        t.search_open_hit(crate::screens::Hit::Document(id), w, cx)
    });
    assert_eq!(view_of(&view, vcx), View::Document(id));
}

#[gpui::test]
fn account_deletion_asks_first_then_opens_the_web_page(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, w, cx| {
        t.nav.workspaces = vec![crate::app::WorkspaceInfo {
            id: t.workspace_id(),
            slug: "acme".into(),
            name: "Acme".into(),
        }];
        t.open_settings_page(crate::data::SettingsPage::Profile, w, cx)
    });
    settle(&view, vcx, false);
    click(&view, vcx, "prof-delete");
    assert_eq!(vcx.opened_url(), None, "nothing happens before confirming");
    view.update(vcx, |t, cx| t.submit_settings_dialog(cx));
    let url = vcx.opened_url().expect("the browser is opened");
    assert!(url.ends_with("/app/acme/settings/delete-account"), "{url}");
    view.read_with(vcx, |t, _| assert!(t.settings.dialog.is_none()));
}
