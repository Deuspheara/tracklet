//! Sub-initiatives, priority and labels with real clicks and keys: nesting from both sides,
//! the outline and rolled-up progress of the list, grouping, filtering and refusing a loop.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers), harness
//! fixture `default` (three initiatives).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go};
use crate::app::Tracklet;
use crate::data::View;
use crate::screens::InitGroup;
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

fn by_name(view: &Entity<Tracklet>, vcx: &mut Vcx, name: &str) -> Uuid {
    view.read_with(vcx, |t, _| {
        let found = t.initiative_rows().into_iter().find(|i| i.name == name);
        found.unwrap_or_else(|| panic!("no initiative {name}")).id
    })
}

fn parent_of(view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid) -> Option<Uuid> {
    view.read_with(vcx, |t, _| t.initiative(id).unwrap().parent)
}

/// The names the list walks, in order.
fn listed(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Vec<String> {
    view.read_with(vcx, |t, _| {
        t.listed_initiatives().into_iter().map(|r| r.name).collect()
    })
}

#[gpui::test]
fn initiatives_nest_from_the_parent_and_from_the_child(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let top = by_name(&view, vcx, "Offline-first launch");
    let open = by_name(&view, vcx, "Open platform");
    let own = view.read_with(vcx, |t, _| t.initiative_scope(top).total);

    go(&view, vcx, View::Initiative(open));
    click(&view, vcx, "init-parent");
    click(&view, vcx, &format!("init-parent-opt-{top}"));
    assert_eq!(parent_of(&view, vcx, open), Some(top));
    view.read_with(vcx, |t, _| {
        assert!(
            t.initiative_scope(top).total > own,
            "the projects under it count"
        );
    });

    // From the parent: the child's row opens it, and the menu creates another under it.
    go(&view, vcx, View::Initiative(top));
    click(&view, vcx, &format!("init-sub-row-{open}"));
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Initiative(open)));
    click(&view, vcx, "init-add-subs");
    click(&view, vcx, "init-new-sub");
    vcx.simulate_input("Plugins");
    keys(&view, vcx, "enter");
    let plugins = by_name(&view, vcx, "Plugins");
    assert_eq!(parent_of(&view, vcx, plugins), Some(open));

    // A tick of the menu takes one out again.
    go(&view, vcx, View::Initiative(open));
    click(&view, vcx, "init-add-subs");
    click(&view, vcx, &format!("init-sub-opt-{plugins}"));
    assert_eq!(parent_of(&view, vcx, plugins), None);
    keys(&view, vcx, "escape cmd-z");
    assert_eq!(parent_of(&view, vcx, plugins), Some(open));

    // The list reads as an outline.
    go(&view, vcx, View::Initiatives);
    view.update(vcx, |t, cx| {
        t.init_ui.group_by = InitGroup::Nothing;
        cx.notify();
    });
    settle(&view, vcx, false);
    let names = listed(&view, vcx);
    let at = names
        .iter()
        .position(|n| n == "Offline-first launch")
        .unwrap();
    assert_eq!(names[at + 1..at + 3], ["Open platform", "Plugins"]);

    // Under one of its own sub-initiatives: refused, and said so.
    view.update(vcx, |t, cx| t.set_initiative_parent(top, Some(plugins), cx));
    assert_eq!(parent_of(&view, vcx, top), None);
    view.read_with(vcx, |t, _| {
        assert!(t.toasts.last().is_some_and(|m| m.0.contains("loop")));
    });

    // Deleting the middle one leaves what was under it at the top level.
    view.update(vcx, |t, cx| t.delete_initiative(open, cx));
    assert_eq!(parent_of(&view, vcx, plugins), None);
}

#[gpui::test]
fn priority_labels_and_the_new_statuses_group_and_filter_the_list(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let open = by_name(&view, vcx, "Open platform");
    let label = view.read_with(vcx, |t, _| t.lookup.workspace_labels()[0].id);

    go(&view, vcx, View::Initiative(open));
    click(&view, vcx, "init-priority");
    keys(&view, vcx, "1");
    click(&view, vcx, "init-labels");
    click(&view, vcx, &format!("init-label-opt-{label}"));
    keys(&view, vcx, "escape");
    click(&view, vcx, "init-status");
    click(
        &view,
        vcx,
        &format!("init-status-opt-{INITIATIVE_PROPOSED}"),
    );
    view.read_with(vcx, |t, _| {
        let r = t.initiative(open).unwrap();
        assert_eq!(
            (r.priority, r.labels, r.status),
            (1, vec![label], INITIATIVE_PROPOSED)
        );
    });

    go(&view, vcx, View::Initiatives);
    click(&view, vcx, "init-display");
    click(&view, vcx, "init-group-opt-1");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.init_ui.group_by, InitGroup::Priority)
    });
    assert_eq!(listed(&view, vcx)[0], "Open platform", "urgent comes first");

    click(&view, vcx, "init-filter");
    click(&view, vcx, "init-filter-priority-1");
    assert_eq!(listed(&view, vcx), ["Open platform"]);
    click(
        &view,
        vcx,
        &format!("init-filter-status-{INITIATIVE_ACTIVE}"),
    );
    assert!(listed(&view, vcx).is_empty());
    keys(&view, vcx, "escape");
    click(&view, vcx, "init-clear-filter");
    assert_eq!(listed(&view, vcx).len(), 3);

    // Grouped by label, the labelled one comes before the rest.
    click(&view, vcx, "init-display");
    click(&view, vcx, "init-group-opt-2");
    assert_eq!(listed(&view, vcx)[0], "Open platform");
}
