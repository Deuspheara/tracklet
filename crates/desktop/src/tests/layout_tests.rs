//! Layout heuristics on `TestAppContext`: for the main routes of the stress workspace at the three
//! supported window sizes, probed containers must have no overlapping sibling blocks (more than 1 px)
//! and no block wider than its container (`screens::shared::layout_probe`). Also the narrow-window
//! rules (sidebar auto-collapse, minimum size constants).
use super::*;
use crate::harness::capture::{Args, apply_route};
use crate::harness::fixtures;
use crate::screens::shared::layout_probe::lq_audit;
use crate::services::window_state::{MIN_WINDOW_H, MIN_WINDOW_W};
use gpui::{px, size};

const SIZES: [(f32, f32); 3] = [(1440., 900.), (1100., 700.), (960., 600.)];

/// (route, state, probed containers that must exist on that page).
const CASES: &[(&str, &str, &[&str])] = &[
    ("project-detail", "", &["pd-overview", "pd-rail"]),
    ("project-detail", "milestones", &[]),
    ("issue", "", &["issue-content", "issue-rail"]),
    ("inbox", "", &["inbox-list"]),
    ("inbox", "selected", &["inbox-list"]),
    ("team", "", &[]),
    ("board", "", &[]),
    ("my-issues", "", &[]),
    ("projects", "", &[]),
    ("cycles", "", &[]),
    ("cycle-detail", "", &[]),
    ("settings-members", "", &[]),
    ("settings-labels", "", &[]),
    ("settings-teams", "", &[]),
];

fn audit(cx: &mut TestAppContext, route: &str, state: &str, (w, h): (f32, f32)) -> Vec<String> {
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    ui::force_probes();
    let (fx, handle) = fixtures::build("stress");
    let (sync, me) = (fx.sync.clone(), fx.me);
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        Tracklet::new(sync, handle, me, Instant::now(), window, cx)
    });
    vcx.simulate_resize(size(px(w), px(h)));
    let args = Args {
        out: String::new(),
        route: route.into(),
        theme: "dark".into(),
        size: (w, h),
        scale: 1.,
        fixture: "stress".into(),
        state: (!state.is_empty()).then(|| state.to_string()),
        script: None,
        accessibility: None,
    };
    view.update_in(vcx, |t, window, cx| {
        fixtures::apply_scene(t, "stress");
        apply_route(t, &args, window, cx);
    });
    vcx.run_until_parked();
    // A second pass lets measured layouts and the sidebar rule settle.
    view.update_in(vcx, |_, _, cx| cx.notify());
    vcx.run_until_parked();
    let found = vcx.update(|_, cx| {
        let defects = lq_audit(cx, 1.);
        let blocks = ui::all_bounds(cx)
            .iter()
            .filter(|(k, _)| k.starts_with("lq|"))
            .count();
        let present: Vec<String> = ui::all_bounds(cx)
            .into_iter()
            .filter_map(|(k, _)| k.strip_prefix("lq|")?.strip_suffix('|').map(String::from))
            .collect();
        (defects, present, blocks)
    });
    drop(fx);
    let (defects, present, blocks) = found;
    let want = CASES
        .iter()
        .find(|c| c.0 == route && c.1 == state)
        .map_or(&[][..], |c| c.2);
    let mut out: Vec<String> = vec![];
    if !want.is_empty() && blocks < want.len() * 4 {
        out.push(format!(
            "only {blocks} probed blocks: the audit would be vacuous"
        ));
    }
    out.extend(
        want.iter()
            .filter(|c| !present.iter().any(|p| p == *c))
            .map(|c| format!("container '{c}' was not rendered")),
    );
    out.extend(
        defects
            .into_iter()
            .map(|d| format!("{}: {}", d.container, d.what)),
    );
    out
}

/// Every main route at one window size; one test per size, so the sizes run side by side.
fn main_routes_fit(cx: &mut TestAppContext, sz: (f32, f32)) {
    let mut failures = vec![];
    for (route, state, _) in CASES {
        for d in audit(cx, route, state, sz) {
            failures.push(format!("{route}:{state} @{}x{}: {d}", sz.0, sz.1));
        }
    }
    assert!(
        failures.is_empty(),
        "layout defects:\n{}",
        failures.join("\n")
    );
}

#[gpui::test]
fn main_routes_have_no_overlap_or_overflow_at_1440x900(cx: &mut TestAppContext) {
    main_routes_fit(cx, SIZES[0]);
}

#[gpui::test]
fn main_routes_have_no_overlap_or_overflow_at_1100x700(cx: &mut TestAppContext) {
    main_routes_fit(cx, SIZES[1]);
}

#[gpui::test]
fn main_routes_have_no_overlap_or_overflow_at_960x600(cx: &mut TestAppContext) {
    main_routes_fit(cx, SIZES[2]);
}

#[gpui::test]
fn sidebar_collapses_below_1000_px_and_returns(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    vcx.simulate_resize(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H)));
    view.update_in(vcx, |_, _, cx| cx.notify());
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert!(t.nav.sidebar_collapsed && t.nav.auto_collapsed);
        assert!(t.nav.narrow_rail());
    });
    vcx.simulate_resize(size(px(1440.), px(900.)));
    view.update_in(vcx, |_, _, cx| cx.notify());
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert!(!t.nav.sidebar_collapsed && !t.nav.narrow_rail());
    });
}
