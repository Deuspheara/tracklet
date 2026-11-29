//! Teams with real clicks: a sub-team made from the dialog, appearance, members, and the sidebar
//! order.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::click;
use crate::app::Tracklet;
use crate::data::{SettingsPage, teams_in_tree};
use gpui::{Entity, TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

// Tall enough for the whole team page: clicks only reach what is on screen.
const WIN: (f32, f32) = (1440., 2400.);

type Vcx = VisualTestContext;

fn open_teams(view: &Entity<Tracklet>, vcx: &mut Vcx) {
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Teams, window, cx)
    });
    settle(view, vcx, false);
}

fn named(view: &Entity<Tracklet>, vcx: &mut Vcx, name: &str) -> Uuid {
    view.read_with(vcx, |t, _| {
        let found = t.lookup.teams.iter().find(|x| x.name == name);
        found.unwrap_or_else(|| panic!("no team {name}")).id
    })
}

#[gpui::test]
fn a_sub_team_takes_what_it_inherits_from_its_parent(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    open_teams(&view, vcx);
    let parent = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    click(&view, vcx, "team-new");
    vcx.simulate_input("Icons");
    settle(&view, vcx, false);
    click(&view, vcx, "team-parent-1");
    // Cycles stay its own.
    click(&view, vcx, "team-inherit-3");
    click(&view, vcx, "dlg-ok");
    let child = named(&view, vcx, "Icons");
    view.read_with(vcx, |t, _| {
        let team = t.lookup.team(child).unwrap();
        assert_eq!(team.parent, Some(parent));
        assert_eq!(team.inherits, INHERIT_ALL - INHERIT_CYCLES);
        // Its statuses arrive from the server as copies of the parent's: none are made here.
        assert!(
            t.lookup
                .states_by_team
                .get(&child)
                .is_none_or(Vec::is_empty)
        );
        let order: Vec<(usize, Uuid)> = teams_in_tree(&t.lookup.teams)
            .into_iter()
            .map(|(d, t)| (d, t.id))
            .collect();
        let at = order.iter().position(|x| x.1 == parent).unwrap();
        assert_eq!(order[at + 1], (1, child), "listed under its parent");
    });
}

#[gpui::test]
fn a_team_gets_an_icon_a_colour_and_members(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    open_teams(&view, vcx);
    let team = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    view.update(vcx, |t, cx| {
        t.settings.team_sel = Some(team);
        t.settings_seed(cx);
        cx.notify();
    });
    settle(&view, vcx, false);
    click(&view, vcx, "team-icon-2");
    click(&view, vcx, "team-color-3");
    view.read_with(vcx, |t, _| {
        let info = t.lookup.team(team).unwrap();
        assert_eq!(info.icon, crate::data::TEAM_ICONS[1]);
        assert!(info.color.is_some() && info.parent.is_none());
    });
    // Back to the initial, keeping the colour.
    click(&view, vcx, "team-icon-0");
    view.read_with(vcx, |t, _| {
        let info = t.lookup.team(team).unwrap();
        assert!(info.icon.is_empty() && info.color.is_some());
    });

    let members = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.read_with(vcx, |t, _| t.team_members(team).len())
    };
    let before = members(&view, vcx);
    for added in 1..=2 {
        click(&view, vcx, "team-add-member");
        // The menu takes the keyboard in the frame after the one that opens it.
        vcx.update(|_, _| {});
        settle(&view, vcx, false);
        for key in ["home", "enter"] {
            vcx.simulate_keystrokes(key);
            settle(&view, vcx, false);
        }
        assert_eq!(members(&view, vcx), before + added);
    }
    // Taken out again (never myself), and undone.
    let row = view.read_with(vcx, |t, _| {
        t.team_members(team).iter().position(|m| m.0 != t.me)
    });
    let row = row.expect("someone else is in the team");
    click(&view, vcx, &format!("team-remove-{row}"));
    assert_eq!(members(&view, vcx), before + 1);
    view.update(vcx, |t, cx| {
        let at = t.toasts.last().expect("a toast").1;
        assert!(t.toast_undo_available(at));
        t.undo_from_toast(at, cx);
    });
    settle(&view, vcx, false);
    assert_eq!(members(&view, vcx), before + 2);
}
