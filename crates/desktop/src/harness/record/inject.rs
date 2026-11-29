//! Input injection into an offscreen window: `Rig` (pointer, keys, scroll, frames) and the
//! interaction states (`hover:`, `pressed:`, `focus:`, `menu-open`, `dragging`).
//!
//! Owns: `Rig`, `ix_state`. Depends on: `targets::target`.
//! Not allowed: script parsing or encoding.
use super::STEP;
use super::targets::target;
use crate::app::Tracklet;
use gpui::{
    AnyWindowHandle, AppContext as _, AsyncApp, Entity, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, ScrollDelta, ScrollEvent,
    TouchPhase, WindowHandle, point, px,
};
use image::RgbaImage;
use std::time::Duration;
use web_time::Instant;

/// Synthetic pointer/keyboard state of one offscreen window.
pub struct Rig {
    pub any: AnyWindowHandle,
    pub view: Entity<Tracklet>,
    pub mouse: gpui::Point<Pixels>,
    pub down: Option<MouseButton>,
}

impl Rig {
    /// Create a rig bound to `window` (switches frame recording to manual).
    pub fn new(cx: &mut AsyncApp, window: WindowHandle<Tracklet>) -> Self {
        crate::frames::set_manual(true);
        let view = window
            .update(cx, |_, _, cx| cx.entity())
            .expect("window alive");
        Rig {
            any: window.into(),
            view,
            mouse: point(px(0.), px(0.)),
            down: None,
        }
    }

    /// One explicit frame; returns the layout+paint time in ms (excludes GPU present).
    pub fn draw(&self, cx: &mut AsyncApp) -> f32 {
        cx.update_window(self.any, |_, window, cx| {
            let t = Instant::now();
            let a = window.draw(cx);
            a.clear(cx);
            t.elapsed().as_secs_f32() * 1000.
        })
        .unwrap_or(0.)
    }

    /// Dispatch one platform input event.
    pub fn send(&self, cx: &mut AsyncApp, ev: PlatformInput) {
        let _ = cx.update_window(self.any, |_, window, cx| {
            window.dispatch_event(ev, cx);
        });
    }

    /// Pump frames at fixed 8 ms steps for `ms` of real time (animations follow the wall clock).
    pub async fn advance(&self, cx: &mut AsyncApp, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        loop {
            self.draw(cx);
            if Instant::now() >= end {
                break;
            }
            cx.background_executor().timer(STEP).await;
        }
    }

    /// Move the pointer to `p` and send a mouse-move.
    pub fn move_to(&mut self, cx: &mut AsyncApp, p: gpui::Point<Pixels>) {
        self.mouse = p;
        self.send(
            cx,
            PlatformInput::MouseMove(MouseMoveEvent {
                position: p,
                pressed_button: self.down,
                modifiers: Modifiers::default(),
            }),
        );
    }

    /// Press mouse button `b` at the pointer.
    pub fn button_down(&mut self, cx: &mut AsyncApp, b: MouseButton) {
        self.down = Some(b);
        self.send(
            cx,
            PlatformInput::MouseDown(MouseDownEvent {
                button: b,
                position: self.mouse,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
        );
    }

    /// Release mouse button `b` at the pointer.
    pub fn button_up(&mut self, cx: &mut AsyncApp, b: MouseButton) {
        self.down = None;
        self.send(
            cx,
            PlatformInput::MouseUp(MouseUpEvent {
                button: b,
                position: self.mouse,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
        );
    }

    /// Send a keystroke such as `cmd-k` or `tab`.
    pub fn key(&self, cx: &mut AsyncApp, spec: &str) {
        let Ok(ks) = Keystroke::parse_with_os(spec, gpui::OperatingSystem::Mac) else {
            eprintln!("record: bad keystroke {spec:?}");
            return;
        };
        // `dispatch_keystroke` = key-down dispatch, then simulated IME text input when no
        // binding consumed it (typing into the focused TextInput).
        let _ = cx.update_window(self.any, |_, window, cx| {
            window.dispatch_keystroke(ks, cx);
        });
    }

    /// Send a pixel scroll at the pointer.
    pub fn scroll(&self, cx: &mut AsyncApp, dx: f32, dy: f32) {
        self.send(
            cx,
            PlatformInput::Scroll(ScrollEvent {
                position: self.mouse,
                delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
                source: Default::default(),
            }),
        );
    }

    /// Pointer glides to `to` over `ms` in 8 ms steps (drawing each), like a real mouse.
    pub async fn glide(&mut self, cx: &mut AsyncApp, to: gpui::Point<Pixels>, ms: u64) {
        let from = self.mouse;
        let n = (ms / 8).max(1);
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let k = 1. - (1. - k).powi(3);
            let p = point(from.x + (to.x - from.x) * k, from.y + (to.y - from.y) * k);
            self.move_to(cx, p);
            self.draw(cx);
            cx.background_executor().timer(STEP).await;
        }
    }

    /// Window-space centre of a named element, or a literal `x,y`.
    pub fn target(&self, cx: &mut AsyncApp, name: &str) -> Option<gpui::Point<Pixels>> {
        if let Some((x, y)) = name.split_once(',')
            && let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>())
        {
            return Some(point(px(x), px(y)));
        }
        let name = name.to_string();
        self.view.read_with(&*cx, |t, app| target(t, app, &name))
    }

    /// Render the window offscreen to an RGBA image.
    pub fn image(&self, cx: &mut AsyncApp) -> Option<RgbaImage> {
        cx.update_window(self.any, |_, window, _| window.render_to_image().ok())
            .ok()
            .flatten()
    }
}

/// True for `--state` values this module drives.
pub fn is_ix_state(s: &str) -> bool {
    ui::motion::is_interaction_state(s)
}

/// Drive an interaction state on a settled window and leave it on screen with motion finished.
pub async fn ix_state(cx: &mut AsyncApp, window: WindowHandle<Tracklet>, state: &str) {
    let mut rig = Rig::new(cx, window);
    rig.advance(cx, 250).await;
    let (kind, arg) = state.split_once(':').unwrap_or((state, ""));
    match kind {
        "hover" | "pressed" => {
            let Some(p) = rig.target(cx, arg) else {
                eprintln!("ix: unknown element {arg:?}");
                return;
            };
            eprintln!("ix: {arg} at {:?}", p);
            rig.move_to(cx, point(p.x - px(40.), p.y - px(30.)));
            rig.glide(cx, p, 120).await;
            if kind == "pressed" {
                rig.button_down(cx, MouseButton::Left);
            }
            rig.advance(cx, 500).await;
        }
        "focus" => {
            // `focus:next` = one Tab, `focus:tab-N` = N Tabs: keyboard focus ring (focus-visible).
            let n: usize = arg
                .strip_prefix("tab-")
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
            for _ in 0..n {
                rig.key(cx, "tab");
                rig.advance(cx, 40).await;
            }
            rig.advance(cx, 400).await;
        }
        "menu-open" => {
            if arg.is_empty() {
                if let Some(p) = rig.target(cx, "row-1") {
                    rig.move_to(cx, p);
                    rig.advance(cx, 60).await;
                    rig.button_down(cx, MouseButton::Right);
                    rig.button_up(cx, MouseButton::Right);
                }
            } else if let Some(p) = rig.target(cx, arg) {
                rig.move_to(cx, p);
                rig.advance(cx, 60).await;
                rig.button_down(cx, MouseButton::Left);
                rig.button_up(cx, MouseButton::Left);
            }
            rig.advance(cx, 600).await;
        }
        "dragging" => {
            // `dragging` = first card of column 0 over column 2; `dragging:<from>><to>` names both.
            let (from, to) = arg.split_once('>').unwrap_or(("card-0-0", "col-2"));
            let (Some(a), Some(b)) = (rig.target(cx, from), rig.target(cx, to)) else {
                eprintln!("ix: unknown drag endpoints {from:?} {to:?}");
                return;
            };
            let to_p = point(b.x, a.y + px(40.));
            rig.move_to(cx, a);
            rig.advance(cx, 60).await;
            rig.button_down(cx, MouseButton::Left);
            rig.glide(cx, point(a.x + px(14.), a.y + px(10.)), 60).await;
            rig.glide(cx, to_p, 360).await;
            rig.advance(cx, 500).await;
        }
        _ => {}
    }
}
