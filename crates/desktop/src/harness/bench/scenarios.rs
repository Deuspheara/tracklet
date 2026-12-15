//! Draw times of the inbox, the board, its swimlanes and the My issues activity on the rich
//! workspace.
use super::fixture;
use crate::app::Tracklet;
use crate::data::{Grouping, View};
use crate::screens::MyTab;
use gpui::{
    AnyWindowHandle, AppContext as _, AsyncApp, Bounds, Context, Entity, Window, WindowBounds,
    WindowOptions, point, px, size,
};
use std::time::Duration;
use web_time::Instant;

const FRAMES: usize = 200;

/// One open offscreen window on the rich workspace.
pub(super) struct Opened {
    pub window: AnyWindowHandle,
    pub view: Entity<Tracklet>,
}

/// Open the app offscreen on `sync` and `store`.
pub(super) fn open(
    cx: &mut AsyncApp,
    sync: sync_client::runtime::SyncHandle,
    store: store_sqlite::SqliteHandle,
) -> Opened {
    let bounds = Bounds::new(point(px(-30000.), px(-30000.)), size(px(1440.), px(900.)));
    let entity = std::rc::Rc::new(std::cell::RefCell::new(None));
    let out = entity.clone();
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                ..Default::default()
            },
            move |window, cx| {
                let me = fixture::ME;
                let v = cx.new(|cx| Tracklet::new(sync, store, me, Instant::now(), window, cx));
                *out.borrow_mut() = Some(v.clone());
                v
            },
        )
        .expect("open window");
    let view = entity.borrow().clone().expect("view");
    Opened {
        window: window.into(),
        view,
    }
}

/// Draw one frame and return how long it took, in milliseconds.
pub(super) fn draw(cx: &mut AsyncApp, window: AnyWindowHandle) -> f32 {
    cx.update_window(window, |_, window, cx| {
        let t = Instant::now();
        let a = window.draw(cx);
        a.clear(cx);
        t.elapsed().as_secs_f32() * 1000.0
    })
    .unwrap_or_default()
}

/// The percentiles of `frames` and how many miss 120 fps (8.3 ms) and 4 ms.
pub(super) fn summary(frames: &[f32]) -> String {
    let (p50, p95, p99, over_8) = crate::frames::summary(frames, 8.3);
    let over_4 = crate::frames::summary(frames, 4.0).3;
    let n = frames.len();
    format!(
        "\"p50\": {p50:.2}, \"p95\": {p95:.2}, \"p99\": {p99:.2}, \"frames\": {n}, \"over_8_3ms\": {over_8}, \"over_4ms\": {over_4}"
    )
}

/// Go somewhere, then draw `FRAMES` frames, running `step` before each one.
async fn measure(
    cx: &mut AsyncApp,
    o: &Opened,
    name: &str,
    go: impl FnOnce(&mut Tracklet, &mut Window, &mut Context<Tracklet>),
    step: impl Fn(&mut Tracklet, usize),
) -> String {
    let only = std::env::var("TRACKLET_BENCH_ONLY").ok();
    let wanted = only.as_deref().is_none_or(|o| o == name);
    let view = o.view.clone();
    let _ = cx.update_window(o.window, |_, window, cx| {
        view.update(cx, |t, cx| go(t, window, cx));
    });
    draw(cx, o.window);
    cx.background_executor()
        .timer(Duration::from_millis(400))
        .await;
    draw(cx, o.window);
    let count = match (wanted, &only) {
        (false, _) => 0,
        // A single scenario runs long enough to be sampled by a profiler.
        (true, Some(_)) => FRAMES * 10,
        (true, None) => FRAMES,
    };
    let mut frames = vec![];
    for i in 0..count {
        cx.update(|app| {
            view.update(app, |t, cx| {
                step(t, i);
                cx.notify();
            });
        });
        frames.push(draw(cx, o.window));
        cx.background_executor()
            .timer(Duration::from_millis(2))
            .await;
    }
    let line = summary(&frames);
    eprintln!("{name}: {line}");
    format!("    \"{name}\": {{ {line} }}")
}

/// Run every screen scenario; the JSON members of `screens`.
pub(super) async fn run(cx: &mut AsyncApp) -> String {
    let (fx, store) = fixture::fixture(fixture::rows(10_000, true));
    let o = open(cx, fx.sync.clone(), store);
    let mut out = vec![];
    out.push(
        measure(
            cx,
            &o,
            "inbox_scroll",
            |t, w, cx| t.set_view(View::Inbox, w, cx),
            |t, i| {
                t.inbox_ui
                    .scroll
                    .set_offset(point(px(0.), px(-(i as f32) * 132.)))
            },
        )
        .await,
    );
    out.push(
        measure(
            cx,
            &o,
            "board_redraw",
            |t, w, cx| t.set_view(View::Board(fixture::TEAM), w, cx),
            |_, _| {},
        )
        .await,
    );
    out.push(
        measure(
            cx,
            &o,
            "board_scroll",
            |_, _, _| {},
            |t, i| {
                let at = point(px(0.), px(-(((i * 53) % 9000) as f32)));
                for column in t.board_ui.columns.values() {
                    column.set_offset(at);
                }
            },
        )
        .await,
    );
    out.push(
        measure(
            cx,
            &o,
            "board_swimlanes_redraw",
            |t, _, cx| t.set_display_opts(|d| d.sub_grouping = Grouping::Assignee, cx),
            |_, _| {},
        )
        .await,
    );
    out.push(
        measure(
            cx,
            &o,
            "board_swimlanes_scroll",
            |_, _, _| {},
            |t, i| {
                let at = point(px(0.), px(-(((i * 53) % 9000) as f32)));
                t.board_ui.lanes.set_offset(at);
            },
        )
        .await,
    );
    out.push(
        measure(
            cx,
            &o,
            "my_activity_redraw",
            |t, w, cx| {
                t.set_display_opts(|d| d.sub_grouping = Grouping::None, cx);
                t.set_view(View::MyIssues, w, cx);
                t.set_my_tab(MyTab::Activity, cx);
            },
            |_, _| {},
        )
        .await,
    );
    out.push(
        measure(
            cx,
            &o,
            "my_activity_scroll",
            |_, _, _| {},
            |t, i| {
                let at = point(px(0.), px(-(((i * 53) % 7000) as f32)));
                t.my_ui.activity_scroll.set_offset(at);
            },
        )
        .await,
    );
    let _ = cx.update_window(o.window, |_, window, _| window.remove_window());
    out.join(",\n")
}
