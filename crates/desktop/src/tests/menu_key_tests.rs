//! Keyboard flows of every action menu (`ui::nav_menu`): open it as the UI does, drive it with
//! Up / Down / Enter / Esc and its shortcuts, and check that bare list shortcuts never run
//! underneath, that the pointer moves the same cursor and that focus returns to the list.
//!
//! Depends on: `popover_tests` (scene boot at a window size), harness fixture `default`.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::{SettingsPage, View};
use crate::screens::projects::{PdMenu, ProjMenu, ProjMode, Zoom};
use crate::screens::settings::{Confirm, Dialog, Menu};
use crate::screens::{FilterDim, InboxMenu};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use model::ModelKind;

const WIN: (f32, f32) = (1280., 800.);

type Vcx = VisualTestContext;

fn press(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

fn go(view: &Entity<Tracklet>, vcx: &mut Vcx, v: View) {
    view.update_in(vcx, |t, w, cx| t.set_view(v, w, cx));
    settle(view, vcx, false);
}

/// Click the trigger recorded under `key`, like the mouse does.
fn click(view: &Entity<Tracklet>, vcx: &mut Vcx, key: &str) {
    // A menu that just closed still shields input while it fades out.
    std::thread::sleep(ui::motion::EXIT_BASE + std::time::Duration::from_millis(40));
    settle(view, vcx, false);
    let b = vcx
        .update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("no bounds for {key}"));
    vcx.simulate_click(b.center(), Modifiers::default());
    settle(view, vcx, false);
}

fn list_focused(view: &Entity<Tracklet>, vcx: &mut Vcx) -> bool {
    vcx.update(|window, cx| view.read(cx).focus.is_focused(window))
}

/// Nothing a stray list / global shortcut could have done.
fn untouched(view: &Entity<Tracklet>, vcx: &mut Vcx) -> String {
    view.read_with(vcx, |t, _| {
        format!(
            "{:?} {:?} {} {} {} {} {:?}",
            t.view,
            t.detail.as_ref().map(|d| d.id),
            t.cursor,
            t.multi.len(),
            t.create.is_some(),
            t.overlay == Overlay::None && !t.help.open,
            t.inbox_ui.sel,
        )
    })
}

fn first_project(view: &Entity<Tracklet>, vcx: &mut Vcx) -> uuid::Uuid {
    view.read_with(vcx, |t, _| t.lookup.projects[0].id)
}

#[gpui::test]
fn projects_view_and_zoom_menus(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Projects);

    // Display menu: opens on the current mode, Down + Enter picks the timeline.
    click(&view, vcx, "proj-display");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.menu, Some(ProjMenu::Display)));
    let before = untouched(&view, vcx);
    press(&view, vcx, "c j x / ? [ g i");
    assert_eq!(untouched(&view, vcx), before, "bare keys leaked");
    press(&view, vcx, "home down enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.proj.mode, ProjMode::Timeline);
        assert_eq!(t.proj.menu, None);
    });
    assert!(list_focused(&view, vcx), "focus returns after Enter");

    // Zoom: the letter shown beside a level picks it; arrows start on the current one.
    click(&view, vcx, "proj-zoom");
    press(&view, vcx, "w");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.zoom, Zoom::Week));
    click(&view, vcx, "proj-zoom");
    press(&view, vcx, "up enter");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.zoom, Zoom::Month));
    click(&view, vcx, "proj-zoom");
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| {
        assert_eq!((t.proj.menu, t.proj.zoom), (None, Zoom::Month))
    });
    assert!(list_focused(&view, vcx), "focus returns after Esc");

    // Filter: Space / Enter toggle and the menu stays open.
    click(&view, vcx, "proj-filter");
    press(&view, vcx, "home enter down space");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.proj.status_filter.len(), 2);
        assert_eq!(t.proj.menu, Some(ProjMenu::Filter));
    });
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.menu, None));
    assert!(list_focused(&view, vcx));
}

#[gpui::test]
fn project_row_context_menu(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Projects);
    let pid = first_project(&view, vcx);
    let open = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.update(vcx, |t, cx| {
            t.open_entity_menu(EntityTarget::Project(pid), (300., 220.), cx)
        });
        settle(view, vcx, false);
    };
    open(&view, vcx);
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert!(t.nav.entity_menu.is_none()));
    assert!(list_focused(&view, vcx));
    // Third row: favourite.
    open(&view, vcx);
    press(&view, vcx, "end enter");
    view.read_with(vcx, |t, _| {
        assert!(t.nav.entity_menu.is_none());
        assert!(t.nav.favorites.contains(FavKind::Project, pid));
    });
    // First row: open the project.
    open(&view, vcx);
    press(&view, vcx, "home enter");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Project(pid)));
}

#[gpui::test]
fn project_status_lead_member_and_team_menus(cx: &mut TestAppContext) {
    let _g = serial();
    let (fx, view, vcx) = boot_scene(cx, WIN);
    let pid = first_project(&view, vcx);
    view.update_in(vcx, |t, w, cx| t.open_project(pid, w, cx));
    settle(&view, vcx, false);
    let field = |name: &str| {
        fx.sync.read(|c| {
            c.pool
                .get(ModelKind::Project, pid)
                .and_then(|r| r.get(name).cloned())
        })
    };

    click(&view, vcx, "pc-status");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.pd_menu, Some(PdMenu::Status)));
    press(&view, vcx, "end enter"); // Canceled is the last status
    assert_eq!(field("state"), Some(model::Value::Int(3)));
    view.read_with(vcx, |t, _| assert_eq!(t.proj.pd_menu, None));
    assert!(list_focused(&view, vcx));

    click(&view, vcx, "pc-lead");
    press(&view, vcx, "home enter"); // "No lead"
    assert_eq!(field("lead_id"), Some(model::Value::Null));
    click(&view, vcx, "pc-lead");
    press(&view, vcx, "down enter");
    assert!(matches!(field("lead_id"), Some(model::Value::Id(_))));

    click(&view, vcx, "pc-members");
    let n = view.read_with(vcx, |t, _| t.project_members(pid).len());
    press(&view, vcx, "home enter");
    view.read_with(vcx, |t, _| {
        assert_ne!(t.project_members(pid).len(), n, "member toggled");
        assert_eq!(t.proj.pd_menu, Some(PdMenu::Members), "stays open");
    });
    press(&view, vcx, "escape");

    click(&view, vcx, "pc-teams");
    let n = view.read_with(vcx, |t, _| t.project_teams(pid).len());
    press(&view, vcx, "home space");
    view.read_with(vcx, |t, _| assert_ne!(t.project_teams(pid).len(), n));
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.pd_menu, None));
    assert!(list_focused(&view, vcx));
}

#[gpui::test]
fn cycle_row_menu(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Cycles);
    let cid = view.read_with(vcx, |t, _| t.lookup.cycles[0].id);
    let open = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.update(vcx, |t, cx| {
            t.proj.cycle_menu = Some(cid);
            cx.notify();
        });
        settle(view, vcx, false);
    };
    open(&view, vcx);
    let before = untouched(&view, vcx);
    press(&view, vcx, "c j [");
    assert_eq!(untouched(&view, vcx), before);
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.cycle_menu, None));
    assert!(list_focused(&view, vcx));
    open(&view, vcx);
    press(&view, vcx, "home down enter"); // Add to favorites
    view.read_with(vcx, |t, _| {
        assert!(t.nav.favorites.contains(FavKind::Cycle, cid));
        assert_eq!(t.proj.cycle_menu, None);
    });
    open(&view, vcx);
    press(&view, vcx, "home enter"); // Edit cycle
    view.read_with(vcx, |t, _| {
        assert!(t.proj.dlg.is_some(), "edit dialog opened")
    });
}

#[gpui::test]
fn inbox_menus(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    view.update(vcx, |t, cx| t.move_notification_selection(1, cx));
    settle(&view, vcx, false);
    let selected = view.read_with(vcx, |t, _| t.inbox_ui.sel.expect("fixture notification"));

    // Snooze presets: H opens, J does not move the selection, Enter snoozes.
    press(&view, vcx, "h");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.menu, Some(InboxMenu::Snooze))
    });
    let before = untouched(&view, vcx);
    press(&view, vcx, "j k e cmd-backspace");
    assert_eq!(untouched(&view, vcx), before);
    press(&view, vcx, "h");
    view.read_with(vcx, |t, _| assert_eq!(t.inbox_ui.menu, None, "H toggles"));
    press(&view, vcx, "h down enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.menu, None);
        assert!(t.inbox_ui.snoozed.contains_key(&selected));
    });
    assert!(list_focused(&view, vcx));

    // Filter: Right into the type submenu, Left back, Enter picks, picking again clears.
    click(&view, vcx, "inbox-filter");
    press(&view, vcx, "home right");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.menu, Some(InboxMenu::FilterBy(FilterDim::Kind)))
    });
    press(&view, vcx, "left");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.menu, Some(InboxMenu::Filter))
    });
    press(&view, vcx, "home enter escape");
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.inbox_ui.menu,
            Some(InboxMenu::Filter),
            "Esc goes up a level"
        )
    });
    press(&view, vcx, "home enter down enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.filters.kind, Some(1));
        assert_eq!(t.inbox_ui.menu, None);
    });
    click(&view, vcx, "inbox-filter");
    press(&view, vcx, "home enter enter"); // the cursor starts on the active type
    view.read_with(vcx, |t, _| assert_eq!(t.inbox_ui.filters.kind, None));

    // Display options: every row is reachable and the menu stays open.
    click(&view, vcx, "inbox-display");
    press(&view, vcx, "home enter down enter end enter");
    view.read_with(vcx, |t, _| {
        assert!(t.inbox_ui.oldest_first, "ordering flipped");
        assert!(t.inbox_ui.show_snoozed);
        assert!(!t.inbox_ui.show_status, "last chip flipped");
        assert_eq!(t.inbox_ui.menu, Some(InboxMenu::Display));
    });
    press(&view, vcx, "escape");

    // Ellipsis menu.
    click(&view, vcx, "inbox-more");
    press(&view, vcx, "down escape");
    view.read_with(vcx, |t, _| assert_eq!(t.inbox_ui.menu, None));
    assert!(list_focused(&view, vcx));
    // After closing, list keys work again.
    let sel = view.read_with(vcx, |t, _| t.inbox_ui.sel);
    press(&view, vcx, "j");
    view.read_with(vcx, |t, _| assert_ne!(t.inbox_ui.sel, sel));
}

#[gpui::test]
fn settings_menus_are_driven_by_the_keyboard(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, w, cx| {
        t.open_settings_page(SettingsPage::Members, w, cx)
    });
    settle(&view, vcx, false);
    // The filter select starts on the current choice; Down + Enter picks the next.
    click(&view, vcx, "member-filter");
    let before = untouched(&view, vcx);
    press(&view, vcx, "c j g i");
    assert_eq!(untouched(&view, vcx), before, "bare keys leaked");
    press(&view, vcx, "home down enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(
            (t.settings.member_filter, t.settings.menu.clone()),
            (1, None)
        )
    });
    click(&view, vcx, "member-filter");
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert_eq!(t.settings.menu, None));
    // Focus goes back to the select that opened it.
    assert!(vcx.update(|window, cx| window.focused(cx).is_some()));
    // Label row menu: the last row asks to delete.
    view.update_in(vcx, |t, w, cx| {
        t.open_settings_page(SettingsPage::Labels, w, cx)
    });
    settle(&view, vcx, false);
    view.update(vcx, |t, cx| {
        let id = t.lookup.labels.values().map(|l| l.id).min().unwrap();
        t.settings.menu = Some(Menu::Label(id));
        cx.notify();
    });
    settle(&view, vcx, false);
    press(&view, vcx, "end enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.settings.menu, None);
        assert!(matches!(
            t.settings.dialog,
            Some(Dialog::Confirm(Confirm::DeleteLabel(_)))
        ));
    });
}

#[gpui::test]
fn inbox_filters_by_issue_properties(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    // Third entry: priority; its first value is Urgent.
    click(&view, vcx, "inbox-filter");
    press(&view, vcx, "home down down enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.inbox_ui.menu,
            Some(InboxMenu::FilterBy(FilterDim::Priority))
        )
    });
    press(&view, vcx, "home enter");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.filters.priority, Some(1));
        let wanted = |n: &uuid::Uuid| {
            let i = t.inbox_issue_of(*n)?;
            t.sync
                .read(|c| c.pool.get(ModelKind::Issue, i).map(|r| r.int("priority")))
        };
        // Only the selected row may stay although it does not match.
        for n in t.inbox.iter().filter(|n| t.inbox_ui.sel != Some(**n)) {
            assert_eq!(wanted(n), Some(1));
        }
    });
}

#[gpui::test]
fn workspace_switcher_keys(cx: &mut TestAppContext) {
    let _g = serial();
    // Opening the switcher fetches the workspace list on the API thread.
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    press(&view, vcx, "cmd-alt-w");
    view.read_with(vcx, |t, _| assert!(t.nav.ws_menu));
    let before = untouched(&view, vcx);
    press(&view, vcx, "j c down");
    assert_eq!(untouched(&view, vcx), before);
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert!(!t.nav.ws_menu));
    assert!(list_focused(&view, vcx));
    // The same shortcut closes it again.
    std::thread::sleep(ui::motion::SLOW);
    press(&view, vcx, "cmd-alt-w");
    view.read_with(vcx, |t, _| assert!(t.nav.ws_menu));
    press(&view, vcx, "cmd-alt-w");
    view.read_with(vcx, |t, _| assert!(!t.nav.ws_menu));
    // Down from the current workspace to "Preferences".
    std::thread::sleep(ui::motion::SLOW);
    press(&view, vcx, "cmd-alt-w");
    press(&view, vcx, "down enter");
    view.read_with(vcx, |t, _| {
        assert!(matches!(t.view, View::Settings(_)), "{:?}", t.view);
        assert!(!t.nav.ws_menu);
    });
}

#[gpui::test]
fn pointer_moves_the_same_cursor_and_outside_click_restores_focus(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Projects);
    click(&view, vcx, "proj-display");
    settle(&view, vcx, true);
    let pop = vcx
        .update(|_, cx| ui::popover_bounds_of(cx, "projects-menu"))
        .expect("menu painted");
    // Hover the second row (Timeline), then confirm with Enter.
    vcx.simulate_mouse_move(
        point(pop.center().x, pop.top() + px(4. + 32. + 16.)),
        None,
        Modifiers::default(),
    );
    settle(&view, vcx, false);
    press(&view, vcx, "enter");
    view.read_with(vcx, |t, _| assert_eq!(t.proj.mode, ProjMode::Timeline));

    // Closed by its owner (no key, no click): focus still comes back.
    click(&view, vcx, "proj-display");
    view.update(vcx, |t, cx| {
        t.proj.menu = None;
        cx.notify();
    });
    settle(&view, vcx, true);
    assert!(list_focused(&view, vcx));

    click(&view, vcx, "proj-display");
    vcx.simulate_click(point(px(600.), px(500.)), Modifiers::default());
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert_eq!(t.proj.menu, None));
    assert!(list_focused(&view, vcx));
}
