//! Insights flows with real clicks and keys: opening the panel, filtering the view from rows,
//! columns and segments (and undoing it), the table keyboard, the selectors, the pages that
//! have the panel, live updates and a view large enough to be analysed in the background.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::insights::{Dimension, Key, Measure};
use crate::data::{FilterField, Val, View};
use crate::harness::fixtures::Fixture;
use crate::screens::{InsightsTab, MyTab};
use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

type Vcx = VisualTestContext;

fn at(vcx: &mut Vcx, key: &str) -> Bounds<Pixels> {
    vcx.update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("{key} is not on screen"))
}

fn click(view: &Entity<Tracklet>, vcx: &mut Vcx, key: &str) {
    let b = at(vcx, key);
    vcx.simulate_click(b.center(), Modifiers::default());
    settle(view, vcx, false);
}

/// Click row `i` of the open selector menu.
fn pick(view: &Entity<Tracklet>, vcx: &mut Vcx, i: usize) {
    let menu = vcx
        .update(|_, cx| ui::popover_bounds_of(cx, "insights-menu"))
        .expect("the selector menu is open");
    let row = ui::metrics::PICKER_ROW_H;
    // Rows start under the panel's 4 px padding and 1 px outline.
    let y = menu.top() + gpui::px(5. + row * (i as f32 + 0.5));
    vcx.simulate_click(gpui::point(menu.center().x, y), Modifiers::default());
    settle(view, vcx, false);
}

fn keys(view: &Entity<Tracklet>, vcx: &mut Vcx, k: &str) {
    vcx.simulate_keystrokes(k);
    settle(view, vcx, false);
}

/// The default workspace on its first team's list, without motion.
fn team_list(cx: &mut TestAppContext) -> (Fixture, Entity<Tracklet>, &mut Vcx) {
    ui::motion::force_reduce_motion();
    let (fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, w, cx| {
        let team = t.lookup.teams[0].id;
        t.set_view(View::Team(team), w, cx)
    });
    settle(&view, vcx, false);
    (fx, view, vcx)
}

/// `(issues analysed, buckets as (key, issues))` of the panel.
fn report(view: &Entity<Tracklet>, vcx: &mut Vcx) -> (usize, Vec<(Key, usize)>) {
    view.update(vcx, |t, _| {
        let d = t.insights_derived().expect("facts collected");
        let buckets = d.report.buckets.iter().map(|b| (b.key, b.issues)).collect();
        (d.report.issues, buckets)
    })
}

fn listed(view: &Entity<Tracklet>, vcx: &mut Vcx) -> usize {
    view.read_with(vcx, |t, _| t.issue_count)
}

/// Ad-hoc filter chips as `(field, values)`.
fn chips(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Vec<(FilterField, Vec<Val>)> {
    view.read_with(vcx, |t, _| {
        t.filter
            .all_clauses()
            .into_iter()
            .map(|c| (c.field, c.vals))
            .collect()
    })
}

fn open_by_click(view: &Entity<Tracklet>, vcx: &mut Vcx) {
    click(view, vcx, "insights-toggle");
    view.read_with(vcx, |t, _| assert!(t.insights.open));
}

#[gpui::test]
fn the_toolbar_button_opens_a_panel_over_exactly_the_listed_issues(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    assert!(vcx.update(|_, cx| ui::bounds_of(cx, "ins-row-0")).is_none());
    open_by_click(&view, vcx);
    let all = listed(&view, vcx);
    let (n, buckets) = report(&view, vcx);
    assert_eq!(n, all);
    assert_eq!(buckets.iter().map(|b| b.1).sum::<usize>(), all);
    // Filtering the view from elsewhere changes what the panel analyses.
    view.update(vcx, |t, cx| t.apply_filter(|f, _| f.priority = Some(1), cx));
    settle(&view, vcx, false);
    let urgent = listed(&view, vcx);
    assert!(urgent < all);
    assert_eq!(report(&view, vcx).0, urgent);
    click(&view, vcx, "ins-close");
    view.read_with(vcx, |t, _| assert!(!t.insights.open));
}

#[gpui::test]
fn clicking_a_row_filters_the_view_and_clicking_again_undoes_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    open_by_click(&view, vcx);
    let all = listed(&view, vcx);
    let (_, buckets) = report(&view, vcx);
    let (key, size) = buckets[1];
    click(&view, vcx, "ins-row-1");
    assert_eq!(listed(&view, vcx), size);
    assert_eq!(chips(&view, vcx), [(FilterField::Status, vec![key.val()])]);
    assert_eq!(report(&view, vcx).1, [(key, size)]);
    // The mouse leaves the keyboard on the list.
    view.update_in(vcx, |t, w, _| assert!(t.focus.is_focused(w)));
    click(&view, vcx, "ins-row-0");
    assert_eq!(listed(&view, vcx), all);
    assert!(chips(&view, vcx).is_empty());
}

#[gpui::test]
fn a_column_filters_and_a_segment_filters_both_properties(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    open_by_click(&view, vcx);
    let (_, by_status) = report(&view, vcx);
    click(&view, vcx, "insights-chart-col-0");
    assert_eq!(listed(&view, vcx), by_status[0].1);
    click(&view, vcx, "insights-chart-col-0");
    assert!(chips(&view, vcx).is_empty());

    view.update(vcx, |t, cx| {
        t.set_insights_config(
            |c| {
                c.slice = Dimension::Priority;
                c.segment = Some(Dimension::Status);
            },
            cx,
        )
    });
    settle(&view, vcx, false);
    let (bucket, part) = view.update(vcx, |t, _| {
        let d = t.insights_derived().unwrap();
        let b = d.report.buckets[0].clone();
        (b.key, b.parts[0].clone())
    });
    // Marks are numbered like the report's segments.
    let mark = view.update(vcx, |t, _| {
        let d = t.insights_derived().unwrap();
        d.report
            .segments
            .iter()
            .position(|k| *k == part.key)
            .unwrap()
    });
    click(&view, vcx, &format!("insights-chart-mark-0-{mark}"));
    assert_eq!(listed(&view, vcx), part.issues);
    assert_eq!(
        chips(&view, vcx),
        [
            (FilterField::Priority, vec![bucket.val()]),
            (FilterField::Status, vec![part.key.val()]),
        ]
    );
}

#[gpui::test]
fn undoing_a_drill_restores_the_chip_it_replaced(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    // The Active tab is a two-status filter of the user's own.
    view.update(vcx, |t, cx| {
        t.apply_filter(|f, _| f.kinds = [1, 2].into_iter().collect(), cx)
    });
    open_by_click(&view, vcx);
    let active = listed(&view, vcx);
    click(&view, vcx, "ins-row-0");
    assert!(listed(&view, vcx) < active);
    click(&view, vcx, "ins-row-0");
    assert_eq!(listed(&view, vcx), active);
    assert_eq!(
        chips(&view, vcx),
        [(FilterField::Status, vec![Val::Int(1), Val::Int(2)])]
    );
}

#[gpui::test]
fn match_any_filters_are_left_alone(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    view.update(vcx, |t, cx| {
        t.apply_filter(
            |f, _| {
                f.priority = Some(1);
                f.unassigned = true;
                f.migrate();
                f.any = true;
            },
            cx,
        )
    });
    open_by_click(&view, vcx);
    let before = chips(&view, vcx);
    click(&view, vcx, "ins-row-0");
    assert_eq!(chips(&view, vcx), before);
    view.read_with(vcx, |t, _| {
        assert!(t.filter.any);
        assert!(t.toasts.iter().any(|(m, _)| m.contains("match all")));
    });
}

#[gpui::test]
fn the_keyboard_drives_the_table_without_touching_the_list(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = listed(&view, vcx);
    let cursor = view.read_with(vcx, |t, _| t.cursor);
    keys(&view, vcx, "cmd-shift-i");
    view.update_in(vcx, |t, w, _| {
        assert!(t.insights.open && t.insights.focus.is_focused(w))
    });
    keys(&view, vcx, "j down down up");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.insights.cursor, Some(1));
        assert_eq!(t.cursor, cursor, "the list cursor stays");
    });
    // List shortcuts that change issues do nothing here.
    keys(&view, vcx, "e x a p");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.issue_count, all);
        assert!(t.multi.is_empty() && t.picker.is_none());
    });
    keys(&view, vcx, "end");
    let (_, buckets) = report(&view, vcx);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.insights.cursor, Some(buckets.len() - 1))
    });
    keys(&view, vcx, "home enter");
    assert_eq!(listed(&view, vcx), buckets[0].1);
    keys(&view, vcx, "enter");
    assert_eq!(listed(&view, vcx), all, "again undoes it");
    keys(&view, vcx, "t");
    view.read_with(vcx, |t, _| assert_eq!(t.insights.tab, InsightsTab::Trend));
    keys(&view, vcx, "t escape");
    view.update_in(vcx, |t, w, _| {
        assert!(!t.insights.open);
        assert!(t.focus.is_focused(w), "back on the list");
    });
    keys(&view, vcx, "j");
    view.read_with(vcx, |t, _| assert_eq!(t.cursor, cursor + 1));
}

#[gpui::test]
fn segments_unfold_from_the_keyboard_and_filter_the_view(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    keys(&view, vcx, "cmd-shift-i b");
    // "None" is current; the next entry is the first dimension other than the slice.
    keys(&view, vcx, "down enter");
    view.update_in(vcx, |t, w, _| {
        assert_eq!(t.insights.config.segment, Some(Dimension::Assignee));
        assert!(t.insights.focus.is_focused(w), "the menu hands focus back");
    });
    keys(&view, vcx, "down right down");
    let size = view.update(vcx, |t, _| {
        let d = t.insights_derived().unwrap();
        d.report.buckets[0].parts[0].issues
    });
    keys(&view, vcx, "enter");
    assert_eq!(listed(&view, vcx), size);
    assert_eq!(chips(&view, vcx).len(), 2);
}

#[gpui::test]
fn selectors_are_chosen_by_clicking(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    open_by_click(&view, vcx);
    click(&view, vcx, "ins-slice");
    pick(&view, vcx, 1);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.insights.config.slice, Dimension::Assignee);
        assert!(t.insights.menu.is_none());
    });
    click(&view, vcx, "ins-segment");
    pick(&view, vcx, 1);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.insights.config.segment, Some(Dimension::Status))
    });
    click(&view, vcx, "ins-caret-0");
    view.read_with(vcx, |t, _| assert!(t.insights.expanded.is_some()));
    assert!(chips(&view, vcx).is_empty(), "the caret only unfolds");
    click(&view, vcx, "ins-measure");
    pick(&view, vcx, 2);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.insights.config.measure, Measure::LeadTime);
        assert_eq!(t.insights.config.effective_segment(), None);
    });
    // Segments do not apply to durations: the selector is inert.
    click(&view, vcx, "ins-segment");
    view.read_with(vcx, |t, _| assert!(t.insights.menu.is_none()));
    click(&view, vcx, "ins-tab-trend");
    let (n, created) = view.update(vcx, |t, _| {
        assert_eq!(t.insights.tab, InsightsTab::Trend);
        let d = t.insights_derived().unwrap();
        (d.report.issues, d.trend.created + d.trend.earlier)
    });
    assert!(created >= 1 && created <= 2 * n);
}

#[gpui::test]
fn edits_reach_the_open_panel(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    open_by_click(&view, vcx);
    let urgent = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.update(vcx, |t, _| {
            let d = t.insights_derived().unwrap();
            d.report
                .buckets
                .iter()
                .find(|b| b.key == Key::Num(1))
                .map_or(0, |b| b.issues)
        })
    };
    view.update(vcx, |t, cx| {
        t.set_insights_config(|c| c.slice = Dimension::Priority, cx)
    });
    settle(&view, vcx, false);
    let before = urgent(&view, vcx);
    // An edit that moves no row in the list still counts.
    view.update(vcx, |t, cx| {
        let id = t
            .query
            .ids()
            .iter()
            .copied()
            .find(|id| {
                t.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Issue, *id)
                        .is_some_and(|r| r.int("priority") != 1)
                })
            })
            .unwrap();
        t.set_field(&[id], "priority", Value::Int(1), cx);
    });
    settle(&view, vcx, false);
    assert_eq!(urgent(&view, vcx), before + 1);
}

#[gpui::test]
fn the_panel_follows_to_the_pages_that_list_issues(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    open_by_click(&view, vcx);
    let project: Uuid = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    let cycle: Uuid = view.read_with(vcx, |t, _| t.lookup.cycles[0].id);
    let team: Uuid = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    for page in [
        View::Board(team),
        View::MyIssues,
        View::Cycle(cycle),
        View::Project(project),
    ] {
        view.update_in(vcx, |t, w, cx| t.set_view(page.clone(), w, cx));
        settle(&view, vcx, false);
        at(vcx, "insights-panel");
        assert_eq!(report(&view, vcx).0, listed(&view, vcx), "{page:?}");
    }
    // The project overview lists no issues: filtering from the chart moves to them.
    click(&view, vcx, "ins-row-0");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.proj.tab, crate::screens::projects::DetailTab::Issues)
    });
    // No panel (and no button) where there is no list.
    for page in [View::Inbox, View::Projects] {
        view.update_in(vcx, |t, w, cx| t.set_view(page.clone(), w, cx));
        settle(&view, vcx, false);
        view.read_with(vcx, |t, _| assert!(!t.insights_available(), "{page:?}"));
    }
    view.update_in(vcx, |t, w, cx| {
        t.set_view(View::MyIssues, w, cx);
        t.set_my_tab(MyTab::Activity, cx);
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert!(!t.insights_available()));
}

#[gpui::test]
fn leaving_the_page_with_the_keyboard_in_the_panel_returns_it_to_the_list(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    keys(&view, vcx, "cmd-shift-i");
    // Navigation chords keep working from the panel.
    keys(&view, vcx, "g i");
    view.update_in(vcx, |t, w, _| {
        assert_eq!(t.view, View::Inbox);
        assert!(t.focus.is_focused(w));
    });
    keys(&view, vcx, "g m");
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::MyIssues));
}

#[gpui::test]
fn the_command_menu_shows_and_hides_insights(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    keys(&view, vcx, "cmd-k");
    vcx.simulate_input("insights");
    settle(&view, vcx, false);
    keys(&view, vcx, "enter");
    view.update_in(vcx, |t, w, _| {
        assert!(t.insights.open && t.insights.focus.is_focused(w))
    });
    keys(&view, vcx, "cmd-shift-i");
    view.read_with(vcx, |t, _| assert!(!t.insights.open));
}

#[gpui::test]
fn a_large_view_is_analysed_off_the_ui_thread(cx: &mut TestAppContext) {
    ui::motion::force_reduce_motion();
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    ui::force_probes();
    let (fx, handle) = super::fixture_n(10_000);
    let (sync, me) = (fx.sync.clone(), fx.me);
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        Tracklet::new(sync, handle, me, web_time::Instant::now(), window, cx)
    });
    vcx.run_until_parked();
    view.update_in(vcx, |t, w, cx| {
        t.toggle_insights(true, w, cx);
        let started = web_time::Instant::now();
        t.refresh_insights(cx);
        eprintln!("10k: UI thread spent {:?} starting", started.elapsed());
        assert!(t.insights.computing && t.insights.snapshot.is_none());
    });
    vcx.run_until_parked();
    view.update(vcx, |t, _| {
        assert!(!t.insights.computing);
        let started = web_time::Instant::now();
        let d = t.insights_derived().unwrap();
        eprintln!("10k: aggregated in {:?}", started.elapsed());
        assert_eq!(d.report.issues, 10_000);
        let started = web_time::Instant::now();
        t.insights_derived().unwrap();
        assert!(started.elapsed().as_millis() < 5, "cached between frames");
    });
}
