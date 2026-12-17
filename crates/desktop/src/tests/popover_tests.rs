//! Popover regression tests: every popover / menu / dropdown is opened by its real action at three
//! window sizes and must (1) sit fully inside the window, (2) not cover its trigger, (3) leave the
//! layout of the page untouched (no probe moved vs the closed state).
//!
//! Owns: the case table (`CASES`), `run_case`, the edge-placement tests for point-anchored menus.
//! Depends on: harness fixtures (`default` workspace), `ui::{popover_bounds_of, all_bounds}`.
use crate::app::*;
use crate::data::{SettingsPage, View};
use crate::harness::fixtures;
use crate::screens::InboxMenu;
use crate::screens::filters::{Menu, MenuKind, Sub};
use crate::screens::projects::{PdMenu, ProjMenu, ProjMode};
use crate::screens::settings::Menu as SettingsMenu;
use gpui::{Bounds, Context, Pixels, TestAppContext, VisualTestContext, Window, point, px, size};
use std::time::Duration;
use uuid::Uuid;
use web_time::Instant;

/// The window sizes every popover is checked at.
pub(super) const SIZES: [(f32, f32); 3] = [(1440., 900.), (1000., 640.), (800., 560.)];
/// Enter animations shift the panel by up to 4 px until they settle; checks run after they did,
/// this slack only absorbs rounding.
const EPS: f32 = 1.5;

pub(super) type Step = fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>);

pub(super) struct Case {
    pub(super) name: &'static str,
    /// Navigate to the page (popover closed).
    pub(super) setup: Step,
    /// The real action that opens the popover.
    pub(super) open: Step,
    /// Id of the panel (`ui::popover_bounds_of`).
    pub(super) popover: &'static str,
    /// Probe key of the trigger (must not be covered); `None` when anchored to a point or a row.
    pub(super) trigger: Option<&'static str>,
}

fn nothing(_: &mut Tracklet, _: &mut Window, _: &mut Context<Tracklet>) {}

fn first_project(t: &Tracklet) -> Uuid {
    t.lookup.projects.first().expect("fixture project").id
}

fn first_issue(t: &Tracklet) -> Uuid {
    *t.query.ids().first().expect("fixture issue")
}

fn to_project(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    let id = first_project(t);
    t.open_project(id, w, cx);
}

fn to_detail(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    let id = first_issue(t);
    t.open_detail(id, w, cx);
}

macro_rules! open_with {
    ($name:ident, $body:expr) => {
        fn $name(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
            let f: fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>) = $body;
            f(t, w, cx);
            cx.notify();
        }
    };
}

fn insights_panel(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    t.toggle_insights(false, w, cx);
}

open_with!(insights_slice, |t, _, cx| t
    .choose_insights(crate::screens::InsightsChoice::Slice, cx));
open_with!(pd_lead, |t, _, _| t.proj.pd_menu = Some(PdMenu::Lead));
open_with!(pd_members, |t, _, _| t.proj.pd_menu = Some(PdMenu::Members));
open_with!(pd_teams, |t, _, _| t.proj.pd_menu = Some(PdMenu::Teams));
open_with!(pick_status, |t, w, cx| t.open_picker(
    PickerKind::Status,
    w,
    cx
));
open_with!(pick_priority, |t, w, cx| t.open_picker(
    PickerKind::Priority,
    w,
    cx
));
open_with!(pick_assignee, |t, w, cx| t.open_picker(
    PickerKind::Assignee,
    w,
    cx
));
open_with!(pick_label, |t, w, cx| t.open_picker(
    PickerKind::Label,
    w,
    cx
));
open_with!(pick_due, |t, w, cx| t.open_picker(PickerKind::Due, w, cx));
open_with!(pick_estimate, |t, w, cx| t.open_picker(
    PickerKind::Estimate,
    w,
    cx
));
open_with!(pick_parent, |t, w, cx| t.open_picker(
    PickerKind::Parent,
    w,
    cx
));
open_with!(pick_project, |t, w, cx| t.open_picker(
    PickerKind::Project,
    w,
    cx
));
open_with!(pick_cycle, |t, w, cx| t.open_picker(
    PickerKind::Cycle,
    w,
    cx
));
open_with!(pick_relation, |t, w, cx| t.open_picker(
    PickerKind::RelationType,
    w,
    cx
));
open_with!(pick_team, |t, w, cx| t.open_picker(PickerKind::Team, w, cx));
open_with!(react, |t, w, cx| t.open_reaction_picker(
    None,
    ISSUE_REACTION_ANCHOR,
    w,
    cx
));
open_with!(filter_menu, |t, w, cx| t.toggle_filter_menu(w, cx));
open_with!(display_pop, |t, w, cx| t.toggle_display_popover(w, cx));
open_with!(ctx_menu, |t, w, cx| {
    let id = first_issue(t);
    t.open_context_menu(id, point(px(420.), px(260.)), w, cx);
});
open_with!(ws_switcher, |t, _, _| t.nav.ws_menu = true);
open_with!(inbox_more, |t, _, _| t.inbox_ui.menu =
    Some(InboxMenu::Ellipsis));
open_with!(inbox_filter, |t, _, _| t.inbox_ui.menu =
    Some(InboxMenu::Filter));
open_with!(inbox_display, |t, _, _| t.inbox_ui.menu =
    Some(InboxMenu::Display));
open_with!(proj_filter, |t, _, _| t.proj.menu = Some(ProjMenu::Filter));
open_with!(proj_display, |t, _, _| t.proj.menu =
    Some(ProjMenu::Display));
open_with!(proj_zoom, |t, _, _| t.proj.menu = Some(ProjMenu::Zoom));
open_with!(cycle_menu, |t, _, _| t.proj.cycle_menu =
    t.lookup.cycles.first().map(|c| c.id));
open_with!(entity_menu, |t, _, _| {
    let id = first_project(t);
    t.nav.entity_menu = Some(EntityMenu {
        target: EntityTarget::Project(id),
        x: 300.,
        y: 200.,
    });
});
open_with!(settings_filter, |t, _, _| t.settings.menu =
    Some(SettingsMenu::MemberFilter));

fn to_team(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    if let Some(e) = t.lookup.teams.first().map(|x| x.id) {
        t.set_view(View::Team(e), w, cx);
    }
}
fn to_inbox(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    t.set_view(View::Inbox, w, cx);
}
fn to_projects(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    t.set_view(View::Projects, w, cx);
}
fn to_timeline(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    t.set_view(View::Projects, w, cx);
    t.proj.mode = ProjMode::Timeline;
}
fn to_cycles(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    t.set_view(View::Cycles, w, cx);
}
fn to_members(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    t.open_settings_page(SettingsPage::Members, w, cx);
}

#[rustfmt::skip]
pub(super) const CASES: &[Case] = &[
    Case { name: "project lead menu", setup: to_project, open: pd_lead, popover: "pd-people-menu", trigger: Some("pc-lead") },
    Case { name: "project members menu", setup: to_project, open: pd_members, popover: "pd-people-menu", trigger: Some("pc-members") },
    Case { name: "project teams menu", setup: to_project, open: pd_teams, popover: "pd-people-menu", trigger: Some("pc-teams") },
    Case { name: "detail status picker", setup: to_detail, open: pick_status, popover: "picker-pop", trigger: Some("prop-status") },
    Case { name: "detail priority picker", setup: to_detail, open: pick_priority, popover: "picker-pop", trigger: Some("prop-priority") },
    Case { name: "detail assignee picker", setup: to_detail, open: pick_assignee, popover: "picker-pop", trigger: Some("prop-assignee") },
    Case { name: "detail label picker", setup: to_detail, open: pick_label, popover: "picker-pop", trigger: Some("prop-labels") },
    Case { name: "detail due date picker", setup: to_detail, open: pick_due, popover: "picker-pop", trigger: Some("prop-due") },
    Case { name: "detail estimate picker", setup: to_detail, open: pick_estimate, popover: "picker-pop", trigger: Some("prop-estimate") },
    Case { name: "detail parent picker", setup: to_detail, open: pick_parent, popover: "picker-pop", trigger: Some("prop-parent") },
    Case { name: "detail project picker", setup: to_detail, open: pick_project, popover: "picker-pop", trigger: Some("prop-project") },
    Case { name: "detail cycle picker", setup: to_detail, open: pick_cycle, popover: "picker-pop", trigger: Some("prop-cycle") },
    Case { name: "detail relation picker", setup: to_detail, open: pick_relation, popover: "picker-pop", trigger: None },
    Case { name: "detail team picker", setup: to_detail, open: pick_team, popover: "picker-pop", trigger: None },
    Case { name: "list assignee picker", setup: to_team, open: pick_assignee, popover: "picker-pop", trigger: None },
    Case { name: "list status picker", setup: to_team, open: pick_status, popover: "picker-pop", trigger: None },
    Case { name: "list due date picker", setup: to_team, open: pick_due, popover: "picker-pop", trigger: None },
    Case { name: "filter menu", setup: to_team, open: filter_menu, popover: "fx-root-pop", trigger: Some("fx-filter-btn") },
    Case { name: "display popover", setup: to_team, open: display_pop, popover: "fx-display-pop", trigger: Some("fx-display-btn") },
    Case { name: "context menu", setup: to_team, open: ctx_menu, popover: "fx-root-pop", trigger: None },
    Case { name: "workspace switcher", setup: nothing, open: ws_switcher, popover: "ws-switcher", trigger: Some("ws-menu-hit") },
    Case { name: "inbox ellipsis menu", setup: to_inbox, open: inbox_more, popover: "inbox-menu", trigger: Some("inbox-more") },
    Case { name: "inbox filter menu", setup: to_inbox, open: inbox_filter, popover: "inbox-menu", trigger: Some("inbox-filter") },
    Case { name: "inbox display menu", setup: to_inbox, open: inbox_display, popover: "inbox-menu", trigger: Some("inbox-display") },
    Case { name: "projects filter menu", setup: to_projects, open: proj_filter, popover: "projects-menu", trigger: Some("proj-filter") },
    Case { name: "projects display menu", setup: to_projects, open: proj_display, popover: "projects-menu", trigger: Some("proj-display") },
    Case { name: "projects zoom menu", setup: to_timeline, open: proj_zoom, popover: "projects-menu", trigger: Some("proj-zoom") },
    Case { name: "cycle menu", setup: to_cycles, open: cycle_menu, popover: "cycle-menu", trigger: None },
    Case { name: "entity menu", setup: to_projects, open: entity_menu, popover: "entity-menu-pop", trigger: None },
    Case { name: "settings member filter", setup: to_members, open: settings_filter, popover: "settings-menu", trigger: Some("member-filter") },
    Case { name: "detail reaction picker", setup: to_detail, open: react, popover: "reaction-picker", trigger: Some("react-issue") },
    Case { name: "insights selector", setup: insights_panel, open: insights_slice, popover: "insights-menu", trigger: Some("ins-slice") },
];

/// `fixtures::build` keeps its sqlite file in a per-process directory: build one scene at a time.
pub(super) fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn boot_scene(
    cx: &mut TestAppContext,
    (w, h): (f32, f32),
) -> (
    fixtures::Fixture,
    gpui::Entity<Tracklet>,
    &mut VisualTestContext,
) {
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    ui::force_probes();
    let (fx, handle) = fixtures::build("default");
    let (sync, me) = (fx.sync.clone(), fx.me);
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        Tracklet::new(sync, handle, me, Instant::now(), window, cx)
    });
    vcx.simulate_resize(size(px(w), px(h)));
    vcx.update(|window, cx| {
        let f = view.read(cx).focus.clone();
        window.focus(&f, cx);
    });
    settle(&view, vcx, false);
    (fx, view, vcx)
}

/// Redraw a few frames (bounds are recorded one frame behind), optionally letting the enter
/// animation finish first.
pub(super) fn settle(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext, animations: bool) {
    for i in 0..4 {
        if animations && i == 2 {
            std::thread::sleep(ui::motion::BASE + Duration::from_millis(80));
        }
        view.update(vcx, |_, cx| cx.notify());
        vcx.run_until_parked();
    }
}

fn win_bounds((w, h): (f32, f32)) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(0.), px(0.)),
        size: size(px(w), px(h)),
    }
}

pub(super) fn inside(b: Bounds<Pixels>, win: (f32, f32)) -> bool {
    f32::from(b.left()) >= -EPS
        && f32::from(b.top()) >= -EPS
        && f32::from(b.right()) <= win.0 + EPS
        && f32::from(b.bottom()) <= win.1 + EPS
}

fn snapshot(vcx: &mut VisualTestContext) -> Vec<(String, Bounds<Pixels>)> {
    vcx.update(|_, cx| ui::all_bounds(cx))
}

fn run_case(c: &Case, win: (f32, f32), cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot_scene(cx, win);
    view.update_in(vcx, |t, w, cx| (c.setup)(t, w, cx));
    settle(&view, vcx, false);
    // Recorded bounds outlive their element: forget those of an earlier window size, so that
    // only what this one paints is compared.
    vcx.update(|_, cx| ui::clear_bounds(cx));
    // Settled frames are judged: a page still arriving would read as a layout shift. Motion
    // follows the wall clock, so wait it out and draw again.
    std::thread::sleep(ui::motion::SLOW);
    settle(&view, vcx, false);
    vcx.update(|_, cx| ui::clear_popover_bounds(cx));
    let before = snapshot(vcx);
    view.update_in(vcx, |t, w, cx| (c.open)(t, w, cx));
    settle(&view, vcx, true);
    let ctx = format!("{} at {}x{}", c.name, win.0, win.1);
    let trigger = c
        .trigger
        .and_then(|k| vcx.update(|_, cx| ui::bounds_of(cx, k)));
    let pop = vcx.update(|_, cx| ui::popover_bounds_of(cx, c.popover));
    let Some(pop) = pop else {
        // The only legitimate absence: the trigger is not on screen (workspace switcher while the
        // sidebar is collapsed at narrow widths).
        assert!(
            c.trigger.is_some() && trigger.is_none() || c.name == "workspace switcher",
            "{ctx}: popover `{}` was not painted",
            c.popover
        );
        return;
    };
    if std::env::var_os("POPOVER_TEST_LOG").is_some() {
        eprintln!("{ctx}: popover {pop:?} trigger {trigger:?}");
    }
    assert!(
        inside(pop, win),
        "{ctx}: popover {pop:?} leaves the window {:?}",
        win_bounds(win)
    );
    assert!(
        f32::from(pop.size.width) > 20. && f32::from(pop.size.height) > 20.,
        "{ctx}: degenerate popover {pop:?}"
    );
    if let Some(t) = trigger {
        let shrunk = Bounds {
            origin: point(t.left() + px(EPS), t.top() + px(EPS)),
            size: size(
                (t.size.width - px(2. * EPS)).max(px(0.)),
                (t.size.height - px(2. * EPS)).max(px(0.)),
            ),
        };
        assert!(
            !pop.intersects(&shrunk),
            "{ctx}: popover {pop:?} covers its trigger {t:?}"
        );
    }
    let after = snapshot(vcx);
    // Rows inside popovers (left over from an earlier size) are not the page's layout.
    for (k, b) in before
        .iter()
        .filter(|(k, _)| !k.starts_with("opt:") && !k.starts_with("menu:"))
    {
        if let Some((_, a)) = after.iter().find(|(k2, _)| k2 == k) {
            let moved = (f32::from(a.origin.x) - f32::from(b.origin.x)).abs() > 0.5
                || (f32::from(a.origin.y) - f32::from(b.origin.y)).abs() > 0.5
                || (f32::from(a.size.width) - f32::from(b.size.width)).abs() > 0.5
                || (f32::from(a.size.height) - f32::from(b.size.height)).abs() > 0.5;
            assert!(
                !moved,
                "{ctx}: opening shifted the layout of `{k}`: {b:?} -> {a:?}"
            );
        }
    }
}

macro_rules! popover_case_tests {
    ($($test:ident => $idx:expr),* $(,)?) => {$(
        #[gpui::test]
        fn $test(cx: &mut TestAppContext) {
            let _g = serial();
            for win in SIZES {
                run_case(&CASES[$idx], win, cx);
            }
        }
    )*};
}

popover_case_tests! {
    project_lead_menu_floats_inside_window => 0,
    project_members_menu_floats_inside_window => 1,
    project_teams_menu_floats_inside_window => 2,
    detail_status_picker_floats_inside_window => 3,
    detail_priority_picker_floats_inside_window => 4,
    detail_assignee_picker_floats_inside_window => 5,
    detail_label_picker_floats_inside_window => 6,
    detail_due_picker_floats_inside_window => 7,
    detail_estimate_picker_floats_inside_window => 8,
    detail_parent_picker_floats_inside_window => 9,
    detail_project_picker_floats_inside_window => 10,
    detail_cycle_picker_floats_inside_window => 11,
    detail_relation_picker_floats_inside_window => 12,
    detail_team_picker_floats_inside_window => 13,
    list_assignee_picker_floats_inside_window => 14,
    list_status_picker_floats_inside_window => 15,
    list_due_picker_floats_inside_window => 16,
    filter_menu_floats_inside_window => 17,
    display_popover_floats_inside_window => 18,
    context_menu_floats_inside_window => 19,
    workspace_switcher_floats_inside_window => 20,
    inbox_ellipsis_menu_floats_inside_window => 21,
    inbox_filter_menu_floats_inside_window => 22,
    inbox_display_menu_floats_inside_window => 23,
    projects_filter_menu_floats_inside_window => 24,
    projects_display_menu_floats_inside_window => 25,
    projects_zoom_menu_floats_inside_window => 26,
    cycle_menu_floats_inside_window => 27,
    entity_menu_floats_inside_window => 28,
    settings_member_filter_floats_inside_window => 29,
    detail_reaction_picker_floats_inside_window => 30,
    insights_selector_floats_inside_window => 31,
}

#[test]
fn case_table_is_in_sync_with_the_generated_tests() {
    assert_eq!(CASES.len(), 32);
}

/// Right-click near each corner of the window: the menu flips / snaps inside, and its submenu
/// flips to the left of the root panel when there is no room on the right.
#[gpui::test]
fn context_menu_near_the_edges_stays_inside(cx: &mut TestAppContext) {
    let _g = serial();
    for win in SIZES {
        for (fx, fy) in [(0.99f32, 0.99f32), (0.99, 0.02), (0.02, 0.99), (0.5, 0.97)] {
            let (_f, view, vcx) = boot_scene(cx, win);
            view.update_in(vcx, to_team);
            settle(&view, vcx, false);
            let at = point(px(win.0 * fx), px(win.1 * fy));
            view.update_in(vcx, |t, w, cx| {
                let id = first_issue(t);
                t.open_context_menu(id, at, w, cx);
            });
            settle(&view, vcx, true);
            let root = vcx
                .update(|_, cx| ui::popover_bounds_of(cx, "fx-root-pop"))
                .expect("context menu painted");
            assert!(inside(root, win), "{win:?} at {fx},{fy}: {root:?}");
            // open the Assign submenu like the right arrow does
            view.update_in(vcx, |t, _, cx| {
                t.open_submenu(Sub::Assign, false, cx);
                if let Some(m) = &mut t.fx.menu {
                    m.sel[0] = 2;
                    m.level = 1;
                }
            });
            settle(&view, vcx, true);
            let sub = vcx
                .update(|_, cx| ui::popover_bounds_of(cx, "fx-sub"))
                .expect("submenu painted");
            assert!(inside(sub, win), "{win:?} sub at {fx},{fy}: {sub:?}");
            assert!(
                !sub.intersects(&Bounds {
                    origin: point(root.left() + px(EPS), root.top() + px(EPS)),
                    size: size(
                        root.size.width - px(2. * EPS),
                        root.size.height - px(2. * EPS)
                    ),
                }),
                "{win:?} at {fx},{fy}: submenu {sub:?} overlaps its root {root:?}"
            );
        }
    }
}

/// The filter submenu opens beside the filter menu and flips left when the window is narrow.
#[gpui::test]
fn filter_submenu_sits_beside_its_menu(cx: &mut TestAppContext) {
    let _g = serial();
    for win in SIZES {
        let (_f, view, vcx) = boot_scene(cx, win);
        view.update_in(vcx, |t, w, cx| {
            to_team(t, w, cx);
            t.open_menu(Menu::new(MenuKind::Filter), w, cx);
        });
        settle(&view, vcx, false);
        view.update_in(vcx, |t, _, cx| {
            t.open_submenu(Sub::Field(crate::data::FilterField::Status), true, cx);
        });
        settle(&view, vcx, true);
        let root = vcx
            .update(|_, cx| ui::popover_bounds_of(cx, "fx-root-pop"))
            .expect("filter menu painted");
        let sub = vcx
            .update(|_, cx| ui::popover_bounds_of(cx, "fx-sub-field"))
            .expect("submenu painted");
        assert!(
            inside(root, win) && inside(sub, win),
            "{win:?}: {root:?} {sub:?}"
        );
        assert!(
            f32::from(sub.left()) >= f32::from(root.right()) - EPS
                || f32::from(sub.right()) <= f32::from(root.left()) + EPS,
            "{win:?}: submenu {sub:?} overlaps root {root:?}"
        );
    }
}

/// Closing a popover removes it (no stale bounds are painted) and a second open works again.
#[gpui::test]
fn popover_closes_and_reopens(cx: &mut TestAppContext) {
    let _g = serial();
    let (_f, view, vcx) = boot_scene(cx, SIZES[0]);
    view.update_in(vcx, to_project);
    settle(&view, vcx, false);
    vcx.update(|_, cx| ui::clear_popover_bounds(cx));
    view.update_in(vcx, pd_lead);
    settle(&view, vcx, true);
    assert!(
        vcx.update(|_, cx| ui::popover_bounds_of(cx, "pd-people-menu"))
            .is_some()
    );
    view.update_in(vcx, |t, _, cx| {
        t.proj.pd_menu = None;
        cx.notify();
    });
    vcx.update(|_, cx| ui::clear_popover_bounds(cx));
    settle(&view, vcx, false);
    assert!(
        vcx.update(|_, cx| ui::popover_bounds_of(cx, "pd-people-menu"))
            .is_none()
    );
    view.update_in(vcx, pd_lead);
    settle(&view, vcx, true);
    assert!(
        vcx.update(|_, cx| ui::popover_bounds_of(cx, "pd-people-menu"))
            .is_some()
    );
}

/// A menu a page builds itself is drawn once more, fading, after it closes, and not after the
/// page was left.
#[gpui::test]
fn page_menus_and_the_reaction_picker_fade_out(cx: &mut TestAppContext) {
    let _one = serial();
    let (_fx, view, vcx) = boot_scene(cx, SIZES[0]);
    let issue = view.read_with(vcx, |t, _| first_issue(t));
    let close_and_draw = |vcx: &mut VisualTestContext, close: Step| {
        crate::screens::shared::popover::take_faded();
        view.update_in(vcx, |t, w, cx| {
            close(t, w, cx);
            cx.notify();
        });
        vcx.run_until_parked();
        crate::screens::shared::popover::take_faded()
    };
    let open = |vcx: &mut VisualTestContext, step: Step| {
        view.update_in(vcx, |t, w, cx| {
            step(t, w, cx);
            cx.notify();
        });
        settle(&view, vcx, false);
    };

    open(vcx, |t, w, cx| {
        t.set_view(View::Settings(SettingsPage::Members), w, cx)
    });
    open(vcx, |t, _, _| {
        t.settings.menu = Some(SettingsMenu::MemberFilter)
    });
    assert_eq!(
        close_and_draw(vcx, |t, _, _| t.settings.menu = None),
        Some("settings-menu")
    );
    open(vcx, |t, _, _| {
        t.settings.menu = Some(SettingsMenu::MemberFilter)
    });
    assert_eq!(
        close_and_draw(vcx, |t, w, cx| t.set_view(View::Inbox, w, cx)),
        None
    );

    open(vcx, |t, w, cx| t.open_import(w, cx));
    open(vcx, |t, _, _| {
        if let Some(i) = &mut t.import {
            i.menu = Some(ImportMenu::Team);
        }
    });
    assert_eq!(
        close_and_draw(vcx, |t, _, _| {
            if let Some(i) = &mut t.import {
                i.menu = None;
            }
        }),
        Some("import-menu")
    );
    open(vcx, |t, w, cx| t.close_overlay(w, cx));

    view.update_in(vcx, |t, w, cx| t.open_detail(issue, w, cx));
    settle(&view, vcx, false);
    open(vcx, |t, w, cx| {
        t.open_reaction_picker(None, ISSUE_REACTION_ANCHOR, w, cx)
    });
    assert_eq!(
        close_and_draw(vcx, |t, w, cx| t.close_reaction_picker(w, cx)),
        Some("reaction-picker")
    );
}
