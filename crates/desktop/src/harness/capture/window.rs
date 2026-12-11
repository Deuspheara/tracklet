//! Offscreen window lifecycle for a capture: background-only app, window creation, settle, render,
//! save, quit.
//!
//! Owns: `run`, `go_background`. Entry point: `run` (from `main`).
//! Depends on: `routes::apply_route`, `save`, `record::play`.
//! Not allowed: route or state logic.
use super::Args;
use super::accessibility;
use super::routes::apply_route;
use super::save::{capture, is_blank, rescale, window_number};
use crate::app::Tracklet;
use crate::harness::fixtures as fixture;
use gpui::{App, AppContext as _, Bounds, WindowBounds, WindowOptions, point, px, size};
use std::time::Duration;
use ui::Theme;
use web_time::Instant;

/// Captures must never take focus from whatever the user is doing: make the process a
/// background-only app (no Dock icon, cannot become frontmost) before any window exists.
/// Make the process background-only (see `go_background`).
pub fn go_background_pub() {
    go_background()
}

#[cfg(target_os = "macos")]
fn go_background() {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    unsafe {
        if let Some(cls) = AnyClass::get(c"NSApplication") {
            let app: *mut AnyObject = msg_send![cls, sharedApplication];
            // NSApplicationActivationPolicyProhibited = 2
            let _: bool = msg_send![app, setActivationPolicy: 2isize];
        }
    }
}
#[cfg(not(target_os = "macos"))]
fn go_background() {}

/// Run one capture (or clip) to completion and exit the app.
pub fn run(cx: &mut App, args: Args) {
    go_background();
    // Captures are in English wherever they run, unless a language is asked for.
    crate::i18n::choose(&Vec::from_iter(std::env::var("TRACKLET_LANG").ok()));
    if let Some(step) = crate::root::auth::capture_step(&args.route) {
        return crate::root::auth::capture_run(cx, args, step);
    }
    ui::init(cx);
    crate::keymap::install(cx);
    let theme = if args.theme == "light" {
        Theme::light()
    } else {
        Theme::dark()
    };
    ui::set_theme(theme, cx);
    // Offscreen windows have no window buttons: stand-ins show the room the title bar leaves.
    ui::show_stand_in_lights(cx);
    if !fixture::is_known(&args.fixture) {
        eprintln!("unknown --fixture {:?}", args.fixture);
        std::process::exit(2);
    }
    let (fx, handle) = fixture::build(&args.fixture);
    let bounds = Bounds::new(
        point(px(-30000.), px(-30000.)),
        size(px(args.size.0), px(args.size.1)),
    );
    let (sync, me) = (fx.sync.clone(), fx.me);
    let a2 = args.clone();
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let mut t = Tracklet::new(sync, handle, me, Instant::now(), window, cx);
                    fixture::apply_scene(&mut t, &a2.fixture);
                    apply_route(&mut t, &a2, window, cx);
                    // The accessibility check asks where the keyboard went, so a state that moved
                    // it keeps it; pictures are always taken with it on the page.
                    if a2.accessibility.is_none() || window.focused(cx).is_none() {
                        let f = t.focus.clone();
                        window.focus(&f, cx);
                    }
                    t
                })
            },
        )
        .expect("open window");
    cx.spawn(async move |cx| {
        let _fx = fx;
        if args.script.is_some() {
            crate::record::play(cx, window, &args).await;
            cx.update(|cx| cx.quit());
            return;
        }
        // Let two idle frames render, then give the compositor a moment.
        cx.background_executor()
            .timer(Duration::from_millis(1200))
            .await;
        // Interaction states (hover:/pressed:/focus:/menu-open/dragging) inject input and pump
        // frames until motion has settled.
        if let Some(st) = args
            .state
            .as_deref()
            .filter(|s| crate::record::is_ix_state(s))
        {
            crate::record::ix_state(cx, window, st).await;
        }
        if let Some(out) = &args.accessibility {
            // The first question switches accessibility on; the tree follows with a frame.
            let _ = window.update(cx, |_, window, _| accessibility::system_tree(window));
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            // An offscreen window gets no frames of its own: draw the one that sends the tree.
            let _ = cx.update_window(window.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            let tree = window
                .update(cx, |_, window, _| {
                    let mut tree = accessibility::system_tree(window);
                    tree.extend(accessibility::reader_focus(window));
                    tree
                })
                .unwrap_or_default();
            if let Err(e) = std::fs::write(out, tree.join("\n") + "\n") {
                eprintln!("accessibility {out}: {e}");
            }
        }
        // Pictures inside text decode after the first frame, and an offscreen window gets no
        // frames of its own.
        if args
            .state
            .as_deref()
            .is_some_and(|s| s.starts_with("blocks"))
        {
            for _ in 0..2 {
                let _ = cx.update_window(window.into(), |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                });
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
            }
        }
        // Primary: render the scene offscreen through Metal (no Screen Recording permission).
        let direct = window
            .update(cx, |_, window, _| match window.render_to_image() {
                Ok(img) => {
                    img.save(&args.out).is_ok()
                        && !is_blank(&args.out)
                        && rescale(&args.out, img.width(), args.size.0, args.scale)
                }
                Err(e) => {
                    eprintln!("render_to_image: {e:#}");
                    false
                }
            })
            .unwrap_or(false);
        let ok = if direct {
            true
        } else {
            let id = window
                .update(cx, |_, window, _| window_number(window))
                .ok()
                .flatten();
            capture(&args, id)
        };
        eprintln!("capture {}: {}", args.out, if ok { "ok" } else { "FAILED" });
        cx.update(|cx| cx.quit());
        if !ok {
            std::process::exit(2);
        }
    })
    .detach();
}
