//! Initiatives with real clicks and keys: creating one, adding and removing its projects,
//! rolled-up progress, editing, delete and undo, the project page's initiative menu, the
//! keyboard cursor, navigation, links and the command menu.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers), harness
//! fixture `default` (three initiatives).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go};
use crate::app::Tracklet;
use crate::data::View;
use crate::screens::projects::{Dlg, PdMenu};
use crate::screens::{InitDlg, InitMenu, InitTab, NavSpot};
use gpui::{Entity, TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

const WIN: (f32, f32) = (1440., 900.);

type Vcx = VisualTestContext;

fn keys(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

fn type_text(view: &Entity<Tracklet>, vcx: &mut Vcx, text: &str) {
    vcx.simulate_input(text);
    settle(view, vcx, false);
}

fn by_name(view: &Entity<Tracklet>, vcx: &mut Vcx, name: &str) -> Uuid {
    view.read_with(vcx, |t, _| {
        let found = t.initiative_rows().into_iter().find(|i| i.name == name);
        found.unwrap_or_else(|| panic!("no initiative {name}")).id
    })
}

fn projects_of(view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| t.initiative_project_ids(id))
}

fn at(view: &Entity<Tracklet>, vcx: &mut Vcx) -> (View, Option<NavSpot>) {
    view.read_with(vcx, |t, _| (t.view.clone(), t.active_spot()))
}

fn crumbs(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Vec<String> {
    view.read_with(vcx, |t, _| {
        t.breadcrumbs().into_iter().map(|c| c.label).collect()
    })
}

#[gpui::test]
fn an_initiative_is_created_opened_and_given_projects(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    click(&view, vcx, "nav-initiatives");
    assert_eq!(
        at(&view, vcx),
        (View::Initiatives, Some(NavSpot::Initiatives))
    );
    click(&view, vcx, "new-initiative");
    type_text(&view, vcx, "Delight");
    keys(&view, vcx, "enter");
    let id = by_name(&view, vcx, "Delight");
    assert_eq!(at(&view, vcx).0, View::Initiative(id), "it opens");
    assert_eq!(crumbs(&view, vcx), ["Initiatives", "Delight"]);
    view.read_with(vcx, |t, _| {
        let i = t.initiative(id).unwrap();
        assert_eq!((i.status, i.owner), (INITIATIVE_PLANNED, Some(t.me)));
        assert!(t.proj.dlg.is_none());
    });

    // The menu is driven by keys and stays open while projects are ticked.
    click(&view, vcx, "init-empty-add");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.init_ui.menu, Some(InitMenu::Projects(id)))
    });
    keys(&view, vcx, "home enter down space");
    assert_eq!(projects_of(&view, vcx, id).len(), 2);
    keys(&view, vcx, "escape");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.init_ui.menu, None);
        let progress = t.initiative_scope(id);
        let parts: usize = t
            .initiative_project_ids(id)
            .into_iter()
            .map(|p| t.scope_of(t.project_issue_ids(p).into_iter()).2)
            .sum();
        assert!(progress.total > 0);
        assert_eq!(progress.total, parts, "progress adds the projects up");
    });

    // A click on a row of the menu unticks it again.
    let first = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    click(&view, vcx, "init-add-projects");
    click(&view, vcx, &format!("init-project-opt-{first}"));
    assert!(!projects_of(&view, vcx, id).contains(&first));
}

#[gpui::test]
fn a_project_leaves_from_its_row_and_undo_brings_it_back(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let id = by_name(&view, vcx, "Offline-first launch");
    go(&view, vcx, View::Initiative(id));
    let before = projects_of(&view, vcx, id);
    assert_eq!(before.len(), 2);
    click(&view, vcx, &format!("init-remove-{}", before[0]));
    assert_eq!(projects_of(&view, vcx, id), before[1..]);
    assert_eq!(
        at(&view, vcx).0,
        View::Initiative(id),
        "the row did not open"
    );
    view.update(vcx, |t, cx| {
        let at = t.toasts.last().expect("a toast").1;
        assert!(t.toast_undo_available(at));
        t.undo_from_toast(at, cx);
    });
    assert_eq!(projects_of(&view, vcx, id), before);

    // Keyboard: the cursor walks the projects, ⌘⌫ removes one, Enter opens one.
    keys(&view, vcx, "down down");
    view.read_with(vcx, |t, _| assert_eq!(t.init_ui.cursor, Some(before[1])));
    keys(&view, vcx, "up cmd-backspace");
    assert_eq!(projects_of(&view, vcx, id), before[1..]);
    keys(&view, vcx, "cmd-z");
    assert_eq!(projects_of(&view, vcx, id), before);
    keys(&view, vcx, "escape down enter");
    assert_eq!(at(&view, vcx).0, View::Project(before[0]));
}

#[gpui::test]
fn delete_leaves_for_the_list_and_both_undos_restore_everything(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let id = by_name(&view, vcx, "Offline-first launch");
    go(&view, vcx, View::Initiative(id));
    let kept = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.read_with(vcx, |t, _| {
            (
                t.initiative_project_ids(id).len(),
                t.initiative_updates(id).len(),
                t.initiative(id).unwrap().deleted,
            )
        })
    };
    click(&view, vcx, "init-more");
    click(&view, vcx, "init-delete");
    assert_eq!(at(&view, vcx).0, View::Initiatives);
    view.read_with(vcx, |t, _| {
        assert!(t.initiative_rows().iter().all(|i| i.id != id));
        assert!(t.lookup.initiatives.iter().all(|i| i.id != id));
    });
    keys(&view, vcx, "cmd-z");
    by_name(&view, vcx, "Offline-first launch");
    assert_eq!(kept(&view, vcx), (2, 2, false));
    keys(&view, vcx, "cmd-shift-z");
    // Back to the deleted page: it says so and restores.
    keys(&view, vcx, "cmd-[");
    assert_eq!(at(&view, vcx).0, View::Initiative(id));
    assert_eq!(kept(&view, vcx), (2, 2, true));
    click(&view, vcx, "init-restore");
    assert_eq!(kept(&view, vcx), (2, 2, false));
}

#[gpui::test]
fn the_list_is_walked_and_acted_on_from_the_keyboard(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    keys(&view, vcx, "g n");
    assert_eq!(at(&view, vcx).0, View::Initiatives);
    let order: Vec<Uuid> = view.read_with(vcx, |t, _| {
        t.listed_initiatives().iter().map(|i| i.id).collect()
    });
    assert_eq!(order.len(), 3);
    keys(&view, vcx, "j j enter");
    assert_eq!(at(&view, vcx).0, View::Initiative(order[1]));
    keys(&view, vcx, "cmd-[ down cmd-backspace");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.initiative_rows().len(), 2);
        assert_eq!(t.init_ui.cursor, Some(order[1]), "the cursor moves on");
    });
    keys(&view, vcx, "cmd-z");
    click(&view, vcx, "init-tab-completed");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.init_ui.tab, InitTab::Completed);
        assert_eq!(t.listed_initiatives().len(), 1);
    });
    click(&view, vcx, "init-tab-all");
    click(&view, vcx, &format!("init-row-{}", order[2]));
    assert_eq!(at(&view, vcx).0, View::Initiative(order[2]));
}

#[gpui::test]
fn properties_change_from_their_chips_and_the_dialog(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let id = by_name(&view, vcx, "Open platform");
    go(&view, vcx, View::Initiative(id));
    click(&view, vcx, "init-status");
    click(
        &view,
        vcx,
        &format!("init-status-opt-{INITIATIVE_COMPLETED}"),
    );
    // Menu opens on the current owner; Home is "No owner".
    click(&view, vcx, "init-owner");
    keys(&view, vcx, "home enter");
    view.read_with(vcx, |t, _| {
        let i = t.initiative(id).unwrap();
        assert_eq!((i.status, i.owner), (INITIATIVE_COMPLETED, None));
        assert_eq!(t.init_ui.menu, None);
    });

    // The dialog: a wrong date is explained, the owner menu works above it, Enter saves.
    click(&view, vcx, "init-name");
    type_text(&view, vcx, " v2");
    view.update_in(vcx, |t, w, cx| {
        crate::app::focus_input(&t.init_ui.target, w, cx);
        t.init_ui.target.update(cx, |i, cx| i.set_text("soon", cx));
    });
    keys(&view, vcx, "enter");
    view.read_with(vcx, |t, _| {
        assert!(t.init_ui.error.is_some() && t.proj.dlg.is_some())
    });
    view.update(vcx, |t, cx| {
        t.init_ui
            .target
            .update(cx, |i, cx| i.set_text("2025-09-30", cx))
    });
    click(&view, vcx, "init-form-owner");
    click(&view, vcx, "init-owner-opt-1");
    view.read_with(vcx, |t, _| {
        assert!(t.init_ui.owner.is_some());
        assert_eq!(t.proj.dlg, Some(Dlg::Initiative(InitDlg::Edit(Some(id)))));
    });
    click(&view, vcx, "pdlg-ok");
    view.read_with(vcx, |t, _| {
        let i = t.initiative(id).unwrap();
        assert_eq!(i.name, "Open platform v2");
        assert!(i.owner.is_some() && i.target.is_some());
        assert!(t.proj.dlg.is_none());
    });

    // A status update sets the initiative's health; Escape drops one.
    click(&view, vcx, "init-post-update");
    type_text(&view, vcx, "dropped");
    keys(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert!(t.initiative_updates(id).is_empty()));
    click(&view, vcx, "init-post-update");
    type_text(&view, vcx, "Shipping");
    keys(&view, vcx, "cmd-enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.initiative_updates(id)[0].body, "Shipping")
    });
}

#[gpui::test]
fn a_project_page_sets_its_initiative_and_leads_back(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let from = by_name(&view, vcx, "Offline-first launch");
    let other = by_name(&view, vcx, "Open platform");
    go(&view, vcx, View::Initiative(from));
    // "Realtime sync": not a favourite, so the sidebar lights the way it was opened.
    let project = projects_of(&view, vcx, from)[1];
    click(&view, vcx, &format!("init-project-{project}"));
    assert_eq!(
        at(&view, vcx),
        (View::Project(project), Some(NavSpot::Initiatives))
    );
    assert_eq!(
        crumbs(&view, vcx)[..2],
        ["Initiatives", "Offline-first launch"]
    );

    click(&view, vcx, "pc-initiatives");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.proj.pd_menu, Some(PdMenu::Initiatives))
    });
    click(&view, vcx, &format!("pd-initiative-opt-{other}"));
    assert!(projects_of(&view, vcx, other).contains(&project));
    keys(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.pd_menu, None));

    click(&view, vcx, &format!("pd-rail-initiative-{other}"));
    assert_eq!(at(&view, vcx).0, View::Initiative(other));
    keys(&view, vcx, "cmd-[");
    assert_eq!(at(&view, vcx).0, View::Project(project));
    click(&view, vcx, "crumb-1");
    assert_eq!(at(&view, vcx).0, View::Initiative(from));

    // Opened from the projects list, the path is the usual one.
    go(&view, vcx, View::Projects);
    go(&view, vcx, View::Project(project));
    assert_eq!(crumbs(&view, vcx)[0], "Projects");
}

#[gpui::test]
fn the_command_menu_links_and_switcher_reach_initiatives(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    keys(&view, vcx, "cmd-k");
    type_text(&view, vcx, "new initiative");
    keys(&view, vcx, "enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.proj.dlg, Some(Dlg::Initiative(InitDlg::Edit(None))))
    });
    keys(&view, vcx, "escape");

    let id = by_name(&view, vcx, "Team pilot");
    let opened = view.update_in(vcx, |t, w, cx| {
        t.open_deep_link("tracklet://initiative/team%20pilot", w, cx)
    });
    settle(&view, vcx, false);
    assert!(opened);
    assert_eq!(at(&view, vcx).0, View::Initiative(id));
    view.read_with(vcx, |t, _| {
        let link = t.link_for_current().unwrap();
        assert_eq!(link, format!("tracklet://initiative/{id}"));
    });

    // The page's own commands lead the menu.
    keys(&view, vcx, "cmd-k");
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.palette_items[0].label,
            "Add or remove initiative projects…"
        )
    });
    keys(&view, vcx, "enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.init_ui.menu, Some(InitMenu::Projects(id)))
    });
    keys(&view, vcx, "escape o i");
    view.read_with(vcx, |t, _| assert!(t.picker.is_some()));
    type_text(&view, vcx, "open platform");
    keys(&view, vcx, "enter");
    let other = by_name(&view, vcx, "Open platform");
    assert_eq!(at(&view, vcx).0, View::Initiative(other));
}
