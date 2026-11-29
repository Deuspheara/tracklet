//! Project priority, labels and dependencies: their menus and shortcut, what the list shows
//! and filters, and the lines of the timeline.
//!
//! Depends on: `popover_tests` (scene boot at a window size), harness fixture `default`.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::View;
use crate::screens::projects::{DepFilter, Heading, PdMenu, ProjGroup, ProjMode, ProjOrder, Zoom};
use gpui::{Entity, TestAppContext, VisualTestContext};
use model::*;
use ui::a11y::named;
use uuid::Uuid;

const WIN: (f32, f32) = (1440., 900.);

type Vcx = VisualTestContext;

fn press(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

/// The first three projects of the fixture.
fn three(view: &Entity<Tracklet>, vcx: &mut Vcx) -> [Uuid; 3] {
    view.read_with(vcx, |t, _| {
        let p = &t.lookup.projects;
        [p[0].id, p[1].id, p[2].id]
    })
}

/// Give a project a start and a target, in days from an arbitrary day.
fn dates(view: &Entity<Tracklet>, vcx: &mut Vcx, project: Uuid, start: i64, target: i64) {
    view.update(vcx, |t, cx| {
        let day = |d: i64| Value::Int(crate::data::today() + d);
        t.mutate(
            vec![protocol::Op::Update {
                model: ModelKind::Project,
                id: project,
                fields: Fields::from([
                    ("start_date".to_string(), day(start)),
                    ("target_date".to_string(), day(target)),
                    ("state".to_string(), Value::Int(1)),
                ]),
            }],
            cx,
        )
    });
    settle(view, vcx, false);
}

#[gpui::test]
fn p_p_sets_the_priority_of_the_open_project(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let [a, ..] = three(&view, vcx);
    view.update_in(vcx, |t, w, cx| t.open_project(a, w, cx));
    settle(&view, vcx, false);
    press(&view, vcx, "p p");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.proj.pd_menu, Some(PdMenu::Priority))
    });
    press(&view, vcx, "2");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.lookup.project_plans.priority(a), 2);
        assert_eq!(t.proj.pd_menu, None);
    });
    // A second change writes the same plan row.
    press(&view, vcx, "p p");
    press(&view, vcx, "1");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.lookup.project_plans.priority(a), 1)
    });
}

#[gpui::test]
fn labels_and_priority_group_order_and_filter_the_list(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let [a, b, c] = three(&view, vcx);
    let label = view.read_with(vcx, |t, _| t.lookup.workspace_labels()[0].id);
    view.update_in(vcx, |t, w, cx| {
        t.set_project_priority(a, 3, cx);
        t.set_project_priority(c, 1, cx);
        t.toggle_project_label(b, label, cx);
        // Setting a label keeps the priority and the other way round.
        t.toggle_project_label(c, label, cx);
        t.set_view(View::Projects, w, cx);
    });
    settle(&view, vcx, false);
    view.update(vcx, |t, _| {
        assert_eq!(t.lookup.project_plans.priority(c), 1);
        t.proj.order_by = ProjOrder::Priority;
        let ids: Vec<Uuid> = t.shown_projects().iter().map(|r| r.id).collect();
        assert_eq!(ids[..2], [c, a]);
        t.proj.group_by = ProjGroup::Priority;
        let rows = t.shown_projects();
        let groups = t.grouped_projects(&rows);
        assert_eq!(groups[0].0, Heading::Priority(1));
        assert_eq!(groups.last().map(|g| g.0), Some(Heading::Priority(0)));
        t.proj.group_by = ProjGroup::Label;
        let groups = t.grouped_projects(&rows);
        assert_eq!(groups[0].0, Heading::Label(Some(label)));
        assert_eq!(groups[0].1.len(), 2);
        t.proj.label_filter.insert(label);
        t.proj.priority_filter.insert(1);
        let ids: Vec<Uuid> = t.shown_projects().iter().map(|r| r.id).collect();
        assert_eq!(ids, [c]);
        assert!(t.projects_filtered());
    });
}

#[gpui::test]
fn dependencies_refuse_loops_and_turn_red_when_the_dates_break_them(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let [a, b, c] = three(&view, vcx);
    dates(&view, vcx, a, -10, 10);
    dates(&view, vcx, b, 20, 40);
    dates(&view, vcx, c, 5, 30);
    view.update(vcx, |t, cx| {
        t.toggle_project_blocker(b, a, cx);
        t.toggle_project_blocker(c, b, cx);
        // c waits on b which waits on a: a cannot wait on c.
        t.toggle_project_blocker(a, c, cx);
    });
    view.read_with(vcx, |t, _| {
        let plans = &t.lookup.project_plans;
        assert!(plans.blockers(a).is_empty());
        assert_eq!(plans.blockers(c), [b]);
        assert!(
            t.toasts
                .iter()
                .any(|x| x.0.contains("waiting on each other"))
        );
        assert!(!t.dependency_violated(a, b));
        assert!(t.dependency_violated(b, c), "c starts before b ends");
    });
    view.update_in(vcx, |t, w, cx| {
        t.set_view(View::Projects, w, cx);
        t.proj.dep_filter.insert(DepFilter::Violated);
        let ids: Vec<Uuid> = t.shown_projects().iter().map(|r| r.id).collect();
        assert_eq!(ids, [c]);
        t.proj.dep_filter.clear();
        t.proj.mode = ProjMode::Timeline;
        t.proj.zoom = Zoom::Quarter;
        cx.notify();
    });
    settle(&view, vcx, false);
    let name = |view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid| {
        view.read_with(vcx, |t, _| {
            let p = t.lookup.projects.iter().find(|p| p.id == id);
            p.map(|p| p.name.clone()).unwrap_or_default()
        })
    };
    let (a_name, b_name, c_name) = (
        name(&view, vcx, a),
        name(&view, vcx, b),
        name(&view, vcx, c),
    );
    vcx.update(|window, _| {
        named(window, &format!("{a_name} blocks {b_name}"));
        named(
            window,
            &format!("{b_name} blocks {c_name}, starts too early"),
        );
    });
    // Removing the dependency removes its line.
    view.update(vcx, |t, cx| t.toggle_project_blocker(c, b, cx));
    view.read_with(vcx, |t, _| {
        assert!(t.lookup.project_plans.blockers(c).is_empty())
    });
}
