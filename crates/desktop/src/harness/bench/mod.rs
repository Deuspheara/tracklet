//! `--bench-scroll <out.json>`: drives the slow-prone screens offscreen on large synthetic data and
//! records draw times (p50/p95/p99 and slow frames against the 120 Hz budget), then times startup,
//! the local database and applying changes. `TRACKLET_BENCH_INSIGHTS=1` scrolls the list with the
//! insights panel open.
mod data;
mod fixture;
mod scenarios;

use crate::app::Tracklet;
use gpui::{App, AppContext as _, Bounds, WindowBounds, WindowOptions, point, px, size};
use std::time::Duration;
use web_time::Instant;

/// `--bench-scroll <out.json>` argument, if present.
pub fn parse() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|x| x == "--bench-scroll")
        .and_then(|i| a.get(i + 1).cloned())
}

/// Run the bench and write the JSON summary.
pub fn run(cx: &mut App, out: String) {
    crate::capture::go_background_pub();
    crate::frames::set_manual(true);
    ui::init(cx);
    crate::keymap::install(cx);
    let (fx, handle) = fixture::fixture(fixture::rows(10_000, false));
    let (sync, me) = (fx.sync.clone(), fx.me);
    let bounds = Bounds::new(point(px(-30000.), px(-30000.)), size(px(1440.), px(900.)));
    let entity = std::sync::Arc::new(std::sync::Mutex::new(None));
    let e2 = entity.clone();
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                ..Default::default()
            },
            move |window, cx| {
                let v = cx.new(|cx| Tracklet::new(sync, handle, me, Instant::now(), window, cx));
                *e2.lock().unwrap() = Some(v.clone());
                v
            },
        )
        .expect("open window");
    cx.spawn(async move |cx| {
        let _fx = fx;
        let any: gpui::AnyWindowHandle = window.into();
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        let _ = cx.update_window(any, |_, window, cx| { let a = window.draw(cx); a.clear(cx) });
        crate::frames::clear();
        let view = entity.lock().unwrap().clone().unwrap();
        let insights = std::env::var_os("TRACKLET_BENCH_INSIGHTS").is_some();
        if insights {
            let _ = cx.update_window(any, |_, window, cx| {
                view.update(cx, |t, cx| t.toggle_insights(false, window, cx));
                // The first draw starts the collection of the 10k issues.
                { let a = window.draw(cx); a.clear(cx) };
            });
            cx.background_executor().timer(Duration::from_millis(500)).await;
        }
        let steps = 600;
        let t0 = Instant::now();
        for _ in 0..steps {
            cx.update(|app| {
                view.update(app, |t, cx| {
                    t.list_state.scroll_by(px(44. * 3.));
                    cx.notify();
                });
            });
            // Offscreen windows get no display-link frames: draw explicitly and time it
            // (layout + paint of the visible range; excludes GPU present).
            let _ = cx.update_window(any, |_, window, cx| {
                let t = Instant::now();
                { let a = window.draw(cx); a.clear(cx) };
                crate::frames::record(t.elapsed().as_secs_f32() * 1000.0);
            });
            cx.background_executor().timer(Duration::from_millis(8)).await;
        }
        let wall = t0.elapsed().as_secs_f32();
        let frames = crate::frames::snapshot();
        let list = format!(
            "{{\n  \"issues\": 10000,\n  \"insights_panel\": {insights},\n  \"scroll_steps\": {steps},\n  \"wall_s\": {wall:.2},\n  \"list_scroll\": {{ {} }}",
            scenarios::summary(&frames)
        );
        let screens = scenarios::run(cx).await;
        let data = data::run(cx).await;
        let json = format!("{list},\n  \"screens\": {{\n{screens}\n  }},\n  \"data_ms\": {{\n{data}\n  }}\n}}\n");
        std::fs::write(&out, &json).ok();
        eprintln!("{json}");
        cx.update(|cx| cx.quit());
    })
    .detach();
}
