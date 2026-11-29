//! Offscreen input injection for the capture harness: interaction states (`--state hover:row-2`,
//! `pressed:create-btn`, `focus:tab-2`, `menu-open`, `dragging`) and `--record <out.mp4> --script
//! <file.jsonl>` clips.
//!
//! Offscreen windows get neither OS input nor display-link frames, so the rig synthesises
//! `PlatformInput` events through `Window::dispatch_event` and calls `Window::draw` explicitly.
//! gpui animations read the wall clock (`Instant`), so there is no fake clock to advance: motion is
//! settled by drawing at fixed 8 ms steps and really sleeping between them.
//!
//! Script format (`scripts/clips/*.jsonl`), one JSON object per line, times in ms from clip start:
//! `{"meta":{"route":"team","fixture":"list-ref","theme":"dark","size":"1440x900","state":"..."}}`
//! (optional, first line), `{"t_ms":300,"op":"move","to":"row-2","dur_ms":200}` or `"x","y"`,
//! `{"op":"down"|"up"|"click"|"rclick","t_ms":..}`, `{"op":"key","key":"cmd-k"}`,
//! `{"op":"type","text":"abc","dt_ms":40}`, `{"op":"scroll","dy":-120,"dur_ms":200}`,
//! `{"op":"wait","t_ms":1500}` (extends the clip). Targets are element names (see [`target`]) or
//! logical `x,y` strings.
//!
//! Owns: the clip player (`play`) and shared timing constants. Submodules: `script` (parsing),
//! `inject` (`Rig`, interaction states), `targets` (element names), `encode` (ffmpeg, bench json).
//! Not allowed: imported by screens (dev/test only).
use crate::app::Tracklet;
use gpui::{AsyncApp, Pixels, WindowHandle, point};
use std::time::Duration;
use web_time::Instant;

mod encode;
mod inject;
mod script;
mod targets;

use encode::{Encoder, to_logical, write_bench};
pub use inject::{Rig, is_ix_state, ix_state};
#[allow(unused_imports)]
pub use script::{Meta, read_meta};
use script::{Op, parse_script};

/// Timeline resolution of a clip.
pub const FPS: f64 = 120.;
/// Fixed step used to pump frames while settling animations.
const STEP: Duration = Duration::from_millis(8);
/// 120 Hz budget (8.33 ms) plus slack: frames above this are flagged.
const BUDGET_MS: f32 = 8.4;

/// Play `args.script` against the window, encode `args.out` (mp4) and write the per-frame draw
/// times to `target/bench/<clip>.json`.
pub async fn play(
    cx: &mut AsyncApp,
    window: WindowHandle<Tracklet>,
    args: &crate::harness::capture::Args,
) {
    let path = args.script.clone().unwrap_or_default();
    let (_, steps) = parse_script(&std::fs::read_to_string(&path).unwrap_or_default());
    let (w, h) = (args.size.0 as u32, args.size.1 as u32);
    let mut rig = Rig::new(cx, window);
    rig.advance(cx, 1200).await;
    let Some(enc) = Encoder::start(&args.out, w, h) else {
        return;
    };
    let tail = 400.;
    let end_ms = steps.iter().map(|s| s.t).fold(0., f64::max) + tail;
    let total_ticks = (end_ms / 1000. * FPS).ceil() as usize;
    let start = Instant::now();
    let tick_ms = 1000. / FPS;
    let (mut next, mut emitted) = (0usize, 0usize);
    let mut draws: Vec<f32> = vec![];
    let mut glide: Option<(gpui::Point<Pixels>, gpui::Point<Pixels>, f64, f64)> = None;
    let mut scroll: Option<(f32, f32, f64, f64, f32, f32)> = None;
    let mut last: Option<std::sync::Arc<Vec<u8>>> = None;
    let mut rendered_ms: Vec<f32> = vec![];
    while emitted < total_ticks {
        let now = start.elapsed().as_secs_f64() * 1000.;
        // Inject every event that has come due.
        while next < steps.len() && steps[next].t <= now {
            match steps[next].op.clone() {
                Op::Move(to, dur) => {
                    if let Some(p) = rig.target(cx, &to) {
                        if dur <= 0. {
                            rig.move_to(cx, p);
                            glide = None;
                        } else {
                            glide = Some((rig.mouse, p, steps[next].t, dur));
                        }
                    } else {
                        eprintln!("record: unknown target {to:?}");
                    }
                }
                Op::Down(b) => rig.button_down(cx, b),
                Op::Up(b) => rig.button_up(cx, b),
                Op::Key(k) => rig.key(cx, &k),
                Op::Scroll(dx, dy, dur) => {
                    if dur <= 0. {
                        rig.scroll(cx, dx, dy);
                    } else {
                        scroll = Some((dx, dy, steps[next].t, dur, 0., 0.));
                    }
                }
                Op::End => {}
            }
            next += 1;
        }
        if let Some((from, to, t0, dur)) = glide {
            let k = ((now - t0) / dur).clamp(0., 1.) as f32;
            let e = 1. - (1. - k).powi(3);
            rig.move_to(
                cx,
                point(from.x + (to.x - from.x) * e, from.y + (to.y - from.y) * e),
            );
            if k >= 1. {
                glide = None;
            }
        }
        if let Some((dx, dy, t0, dur, done_x, done_y)) = scroll {
            let k = ((now - t0) / dur).clamp(0., 1.) as f32;
            let (tx, ty) = (dx * k, dy * k);
            rig.scroll(cx, tx - done_x, ty - done_y);
            scroll = if k >= 1. {
                None
            } else {
                Some((dx, dy, t0, dur, tx, ty))
            };
        }
        let ms = rig.draw(cx);
        draws.push(ms);
        crate::frames::record(ms);
        let t0 = Instant::now();
        if let Some(img) = rig.image(cx) {
            last = Some(std::sync::Arc::new(to_logical(&img, w, h)));
        }
        rendered_ms.push(t0.elapsed().as_secs_f32() * 1000.);
        let due = ((start.elapsed().as_secs_f64() * 1000. / tick_ms) as usize + 1).min(total_ticks);
        if let Some(f) = &last {
            // Ticks that elapsed while this frame was produced repeat it (a visible stutter).
            enc.push(f, due.saturating_sub(emitted).max(1));
        }
        emitted = due.max(emitted + 1);
        let ahead = (emitted as f64 * tick_ms) - start.elapsed().as_secs_f64() * 1000.;
        if ahead > 1. {
            cx.background_executor()
                .timer(Duration::from_micros((ahead * 1000.) as u64))
                .await;
        }
    }
    let ok = enc.finish();
    write_bench(
        &args.out,
        &draws,
        &rendered_ms,
        total_ticks,
        start.elapsed().as_secs_f32(),
    );
    eprintln!("record {}: {}", args.out, if ok { "ok" } else { "FAILED" });
    if !ok {
        std::process::exit(2);
    }
}
