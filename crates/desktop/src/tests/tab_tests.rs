//! Tabs with real clicks and keys (own histories, pinning, closing, ⌘-click, bringing pinned
//! tabs back) and asking for a new issue from outside the window.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go};
use crate::app::Tracklet;
use crate::data::View;
use crate::services::open_requests::OpenRequest;
use crate::services::window_state::SavedTab;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

const WIN: (f32, f32) = (1440., 900.);

type Vcx = VisualTestContext;

fn keys(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

/// The page of every tab and which one shows.
fn tabs(view: &Entity<Tracklet>, vcx: &mut Vcx) -> (Vec<View>, usize) {
    view.read_with(vcx, |t, _| {
        let tabs = &t.nav.tabs;
        let pages = (0..tabs.list().len())
            .map(|i| tabs.route(i, &t.nav.history).view.clone())
            .collect();
        (pages, tabs.active())
    })
}

#[gpui::test]
fn each_tab_goes_its_own_way_and_pinned_ones_stay(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    view.read_with(vcx, |t, _| assert!(!t.nav.tabs.shown()));
    keys(&view, vcx, "cmd-t");
    assert_eq!(tabs(&view, vcx), (vec![View::Inbox, View::Inbox], 1));
    go(&view, vcx, View::Projects);
    keys(&view, vcx, "ctrl-tab");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
    keys(&view, vcx, "ctrl-shift-tab");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Projects));
    // Back in the second tab goes where that tab has been.
    keys(&view, vcx, "cmd-[");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
    keys(&view, vcx, "cmd-]");

    click(&view, vcx, "tab-new");
    go(&view, vcx, View::Cycles);
    click(&view, vcx, "tab-0");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
    click(&view, vcx, "tab-close-1");
    assert_eq!(tabs(&view, vcx), (vec![View::Inbox, View::Cycles], 0));

    // Pinned: first, and ⌘W leaves it.
    click(&view, vcx, "tab-pin-1");
    assert_eq!(tabs(&view, vcx), (vec![View::Cycles, View::Inbox], 1));
    click(&view, vcx, "tab-0");
    keys(&view, vcx, "cmd-w");
    assert_eq!(tabs(&view, vcx).0.len(), 2);
    keys(&view, vcx, "ctrl-tab cmd-w");
    assert_eq!(tabs(&view, vcx), (vec![View::Cycles], 0));
    view.read_with(vcx, |t, _| {
        assert!(t.nav.tabs.shown(), "a pinned tab keeps the strip");
    });
}

#[gpui::test]
fn pinned_tabs_come_back_and_a_command_click_opens_one(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    // ⌘-click on a sidebar row.
    let at = vcx
        .update(|_, cx| ui::bounds_of(cx, "nav-projects"))
        .expect("the row");
    vcx.simulate_click(at.center(), Modifiers::command());
    settle(&view, vcx, false);
    assert_eq!(tabs(&view, vcx), (vec![View::Inbox, View::Projects], 1));
    click(&view, vcx, "tab-pin-1");
    let saved = view.read_with(vcx, |t, _| t.pinned_tabs());
    let want = SavedTab {
        route: "projects".into(),
        detail: None,
    };
    assert_eq!(saved, std::slice::from_ref(&want));

    // As at the next start: one plain tab, then what was pinned. What is gone is left out.
    view.update(vcx, |t, cx| {
        let here = t.current_route();
        t.nav.history = crate::app::History::new(here);
        t.nav.tabs = Default::default();
        let gone = SavedTab {
            route: format!("project:{}", uuid::Uuid::from_u128(99)),
            detail: None,
        };
        t.restore_tabs(&[want, gone]);
        cx.notify();
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        let list = t.nav.tabs.list();
        assert_eq!(list.len(), 1, "the page showing is the pinned one");
        assert!(list[0].pinned);
    });
}

#[gpui::test]
fn a_new_issue_can_be_asked_for_from_outside_the_window(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Inbox);
    let ask = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.update_in(vcx, |t, window, cx| {
            t.receive_open_request(OpenRequest::Compose, window, cx)
        });
        settle(view, vcx, false);
    };
    ask(&view, vcx);
    vcx.simulate_input("From elsewhere");
    // Asking again keeps what is being written.
    ask(&view, vcx);
    view.read_with(vcx, |t, cx| {
        let title = t.create.as_ref().expect("the composer").title.read(cx);
        assert_eq!(title.text(), "From elsewhere");
    });
}

#[gpui::test]
#[cfg_attr(not(target_os = "macos"), ignore = "the global shortcut is macOS only")]
fn the_global_shortcut_is_a_preference_that_starts_off(cx: &mut TestAppContext) {
    let _g = serial();
    // Tall enough for the whole page: clicks only reach what is on screen.
    let (_fx, view, vcx) = boot_scene(cx, (WIN.0, 1800.));
    view.update_in(vcx, |t, window, cx| {
        assert!(!t.settings.prefs.global_new_issue);
        t.open_settings_page(crate::data::SettingsPage::Preferences, window, cx);
    });
    settle(&view, vcx, false);
    click(&view, vcx, "pref-global-new");
    view.read_with(vcx, |t, _| assert!(t.settings.prefs.global_new_issue));
}
