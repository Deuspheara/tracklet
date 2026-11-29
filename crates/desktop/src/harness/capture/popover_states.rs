//! `--route popover --state <name>`: every popover / menu open state, for the popover capture sweep.
//!
//! Owns: `popover_state`. Called first by `routes::apply_route`; not allowed outside captures.
//! States: `project-lead`, `project-members`, `project-teams`, `relation`, `parent`,
//! `assignee-detail`, `assignee-list`, `status-list`, `date-detail`, `filter-submenu`, `display`,
//! `ctx-bottom`, `ctx-corner`, `ctx-submenu`, `switcher`, `inbox-snooze`, `inbox-display`,
//! `cycle-menu`, `projects-zoom`, `projects-filter`, `entity-menu`, `settings-select`,
//! `project-status`, `slash-composer`, `mention-description` (editor menus at the caret).
use crate::app::{EntityMenu, EntityTarget, PickerKind, Tracklet};
use crate::data::{SettingsPage, View};
use crate::screens::filters::{Menu, MenuKind, Sub};
use crate::screens::projects::{PdMenu, ProjMenu, ProjMode};
use gpui::{Context, EntityInputHandler as _, Window, point, px};

/// Apply popover state `state` when `route == "popover"`; false otherwise.
pub(super) fn popover_state(
    t: &mut Tracklet,
    route: &str,
    state: Option<&str>,
    window: &mut Window,
    cx: &mut Context<Tracklet>,
) -> bool {
    if route != "popover" {
        return false;
    }
    let Some(state) = state else { return true };
    let team = t.lookup.teams.first().map(|x| x.id);
    let first_issue = |t: &Tracklet| t.query.ids().first().copied();
    let detail = |t: &mut Tracklet, window: &mut Window, cx: &mut Context<Tracklet>| {
        if let Some(e) = team {
            t.set_view(View::Team(e), window, cx);
        }
        if let Some(i) = first_issue(t) {
            t.open_detail(i, window, cx);
        }
    };
    let list = |t: &mut Tracklet, window: &mut Window, cx: &mut Context<Tracklet>| {
        if let Some(e) = team {
            t.set_view(View::Team(e), window, cx);
        }
    };
    let project = |t: &mut Tracklet, window: &mut Window, cx: &mut Context<Tracklet>| {
        if let Some(p) = t.lookup.projects.first().map(|p| p.id) {
            t.open_project(p, window, cx);
        }
    };
    match state {
        "slash-composer" | "mention-description" => {
            detail(t, window, cx);
            let composer = state == "slash-composer";
            // After the harness has focused the list: the editor has to own the focus.
            cx.defer_in(window, move |t, window, cx| {
                let Some(d) = &t.detail else { return };
                let input = if composer { &d.comment } else { &d.desc }.clone();
                crate::app::focus_input(&input, window, cx);
                input.update(cx, |i, cx| {
                    for typed in if composer { &["/"][..] } else { &[" ", "@"] } {
                        i.replace_text_in_range(None, typed, window, cx);
                    }
                });
            });
        }
        "project-lead" | "project-members" | "project-teams" | "project-status" => {
            project(t, window, cx);
            t.proj.pd_menu = Some(match state {
                "project-status" => PdMenu::Status,
                "project-lead" => PdMenu::Lead,
                "project-members" => PdMenu::Members,
                _ => PdMenu::Teams,
            });
        }
        "relation" | "parent" | "assignee-detail" | "date-detail" => {
            detail(t, window, cx);
            t.open_picker(
                match state {
                    "relation" => PickerKind::RelationType,
                    "parent" => PickerKind::Parent,
                    "date-detail" => PickerKind::Due,
                    _ => PickerKind::Assignee,
                },
                window,
                cx,
            );
        }
        "assignee-list" | "status-list" => {
            list(t, window, cx);
            t.open_picker(
                if state == "status-list" {
                    PickerKind::Status
                } else {
                    PickerKind::Assignee
                },
                window,
                cx,
            );
        }
        "filter-submenu" => {
            list(t, window, cx);
            t.open_menu(Menu::new(MenuKind::Filter), window, cx);
            t.open_submenu(Sub::Field(crate::data::FilterField::Status), true, cx);
        }
        "display" => {
            list(t, window, cx);
            t.open_menu(Menu::new(MenuKind::Display), window, cx);
        }
        "ctx-bottom" | "ctx-corner" | "ctx-submenu" => {
            list(t, window, cx);
            if let Some(i) = first_issue(t) {
                let at = if state == "ctx-corner" {
                    point(px(1400.), px(870.))
                } else {
                    point(px(620.), px(760.))
                };
                t.open_context_menu(i, at, window, cx);
                if state == "ctx-submenu" {
                    t.open_submenu(Sub::Assign, false, cx);
                    if let Some(m) = &mut t.fx.menu {
                        m.sel[0] = 2;
                        m.level = 1;
                    }
                }
            }
        }
        "switcher" => t.nav.ws_menu = true,
        "inbox-snooze" | "inbox-display" => {
            t.set_view(View::Inbox, window, cx);
            t.rebuild_inbox();
            if let Some(n) = t.inbox.first().copied() {
                t.select_notification(n, cx);
            }
            t.inbox_ui.menu = Some(if state == "inbox-snooze" {
                crate::screens::InboxMenu::Snooze
            } else {
                crate::screens::InboxMenu::Display
            });
        }
        "cycle-menu" => {
            t.set_view(View::Cycles, window, cx);
            t.proj.cycle_menu = t.lookup.cycles.first().map(|c| c.id);
        }
        "projects-zoom" | "projects-filter" => {
            t.set_view(View::Projects, window, cx);
            if state == "projects-zoom" {
                t.proj.mode = ProjMode::Timeline;
                t.proj.menu = Some(ProjMenu::Zoom);
            } else {
                t.proj.menu = Some(ProjMenu::Filter);
            }
        }
        "entity-menu" => {
            t.set_view(View::Projects, window, cx);
            if let Some(p) = t.lookup.projects.first().map(|p| p.id) {
                t.nav.entity_menu = Some(EntityMenu {
                    target: EntityTarget::Project(p),
                    x: 500.,
                    y: 300.,
                });
            }
        }
        "settings-select" => {
            t.open_settings_page(SettingsPage::Members, window, cx);
            t.settings.menu = Some(crate::screens::settings::Menu::MemberFilter);
        }
        _ => {}
    }
    true
}
