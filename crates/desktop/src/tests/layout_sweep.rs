//! The QA sweep's routes and states, rendered headlessly with the real text system and judged by the
//! paint audit (text over text, text cut sideways, text spilling out of its box) at the three
//! supported sizes. The case list is read from `scripts/qa_sweep.sh`, so a new capture route is
//! audited as soon as it is added there.
//!
//! Owns: `cases`, `paint_case`, the sweep test. `LAYOUT_ONLY=<substring>` narrows it,
//! `LAYOUT_REPORT=1` prints every finding instead of failing.
//! Entry points: `qa_routes_paint_cleanly_at_supported_sizes`.
use super::paint_audit::audit_window;
use super::*;
use crate::harness::capture::{Args, apply_route};
use crate::harness::fixtures;
use gpui::{TestDispatcher, px, size};

const SWEEP: &str = include_str!("../../../../scripts/qa_sweep.sh");

/// Probes of the areas that scroll sideways (content is meant to continue past their edges).
const SCROLLERS: [&str; 2] = ["board", "timeline"];

/// Ids of the anchored popovers the sweep opens.
const POPOVERS: [&str; 9] = [
    "picker-pop",
    "fx-root-pop",
    "fx-sub",
    "fx-sub-field",
    "rich-menu",
    "reaction-picker",
    "fx-display-pop",
    "initiative-menu",
    "pd-people-menu",
];

/// `(name, route, state, fixture)` of every case of the sweep script.
fn cases() -> Vec<[&'static str; 4]> {
    let list = SWEEP
        .split("CASES='")
        .nth(1)
        .and_then(|s| s.split('\'').next())
        .unwrap_or_default();
    list.lines()
        .filter_map(|l| <[&str; 4]>::try_from(l.split('|').collect::<Vec<_>>()).ok())
        .collect()
}

/// A test context that shapes text like the app does.
fn real_text_context() -> TestAppContext {
    let cx = TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        std::sync::Arc::new(gpui_apple::AppleTextSystem::new()),
    );
    ui::force_probes();
    ui::motion::force_reduce_motion();
    cx
}

fn paint_case([_, route, state, fixture]: [&str; 4], (w, h): (f32, f32)) -> (usize, Vec<String>) {
    let mut cx = real_text_context();
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let state = (!state.is_empty()).then(|| state.to_string());
    let found = if let Some(step) = crate::root::auth::capture_step(route) {
        let (view, vcx) = cx.add_window_view(|window, cx| {
            crate::root::auth::AuthView::new(step, false, window, cx)
        });
        vcx.simulate_resize(size(px(w), px(h)));
        view.update(vcx, |v, cx| {
            if let Some(s) = &state {
                v.apply_capture_state(s, cx);
            }
        });
        vcx.run_until_parked();
        view.update(vcx, |_, cx| cx.notify());
        vcx.run_until_parked();
        vcx.update(|window, _| audit_window(window, &[]))
    } else {
        let (fx, handle) = fixtures::build(fixture);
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
            fixture: fixture.into(),
            state,
            script: None,
            accessibility: None,
        };
        view.update_in(vcx, |t, window, cx| {
            fixtures::apply_scene(t, &args.fixture);
            apply_route(t, &args, window, cx);
        });
        // Anchored popovers and measured layouts settle over a few frames.
        for _ in 0..3 {
            vcx.run_until_parked();
            view.update_in(vcx, |_, _, cx| cx.notify());
        }
        vcx.run_until_parked();
        let found = vcx.update(|window, cx| {
            let scrollers: Vec<_> = SCROLLERS
                .iter()
                .filter_map(|k| ui::probe_of(cx, k))
                .collect();
            let (glyphs, mut defects) = audit_window(window, &scrollers);
            // Floating panels stay inside the window (their content scrolls when it is short).
            let panels = ui::probe_of(cx, "modal-panel")
                .map(|b| ("modal", b))
                .into_iter()
                .chain(
                    POPOVERS
                        .iter()
                        .filter_map(|k| ui::popover_bounds_of(cx, k).map(|b| (*k, b))),
                );
            for (name, b) in panels {
                let fits = b.left() >= px(0.)
                    && b.top() >= px(0.)
                    && b.right() <= px(w + 1.)
                    && b.bottom() <= px(h + 1.);
                if !fits {
                    defects.push(format!("panel '{name}' leaves the window: {b:?}"));
                }
            }
            // A dialog starts inside the window even when it has to scroll.
            if let Some(b) = ui::probe_of(cx, "dialog-card")
                && (b.top() < px(0.) || (b.size.height < px(h - 48.) && b.bottom() > px(h + 1.)))
            {
                defects.push(format!("dialog leaves the window: {b:?}"));
            }
            (glyphs, defects)
        });
        drop(fx);
        found
    };
    cx.quit();
    found
}

#[test]
fn qa_routes_paint_cleanly_at_supported_sizes() {
    let only = std::env::var("LAYOUT_ONLY").unwrap_or_default();
    let report = std::env::var_os("LAYOUT_REPORT").is_some();
    let mut failures = vec![];
    let all = cases();
    assert!(all.len() > 100, "the sweep list was not parsed");
    for case in all {
        let [name, _, state, _] = case;
        // Pointer-driven states need the interaction harness.
        if !name.contains(&only) || ui::motion::is_interaction_state(state) {
            continue;
        }
        for sz in [(1440., 900.), (1100., 700.), (960., 600.)] {
            let (glyphs, defects) = paint_case(case, sz);
            if glyphs < 20 {
                failures.push(format!("{name} @{}x{}: only {glyphs} glyphs", sz.0, sz.1));
            }
            failures.extend(
                defects
                    .into_iter()
                    .map(|d| format!("{name} @{}x{}: {d}", sz.0, sz.1)),
            );
        }
    }
    if report {
        println!("{}", failures.join("\n"));
    } else {
        assert!(
            failures.is_empty(),
            "layout defects:\n{}",
            failures.join("\n")
        );
    }
}
