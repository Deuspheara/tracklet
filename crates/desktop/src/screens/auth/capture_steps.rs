//! Capture-only entry points for the auth routes (no shell, no fixture workspace).
//!
//! Owns: `capture_step`, `capture_run`, `AuthView::apply_capture_state`.
//! Entry points: `capture_step` / `capture_run` (called from `harness::capture`).
//! Depends on: `harness::capture`.
use super::state::*;
use crate::i18n::{self, t};
use gpui::{App, Context, Entity, px};
use std::time::Duration;
use ui::TextInput;
use web_time::Instant;

impl AuthView {
    /// Apply capture state.
    pub fn apply_capture_state(&mut self, state: &str, cx: &mut Context<Self>) {
        let set = |i: &Entity<TextInput>, s: &str, cx: &mut Context<Self>| {
            i.update(cx, |i, cx| i.set_text(s, cx))
        };
        self.sent_to = "robin.sato@example.com".into();
        if self.step == Step::Link {
            self.link = Some(LinkOffer {
                token: "ml_capture".into(),
                email: Some(self.sent_to.clone()),
            });
        }
        for part in state.split('+') {
            match part {
                "filled" => match self.step {
                    Step::Email | Step::Landing => set(&self.email, "robin.sato@example.com", cx),
                    Step::Code => set(&self.code, "KY7N-252H", cx),
                    Step::Join => set(&self.join_code, "tracklet://invite/inv_8Jq2mVxP4s", cx),
                    Step::Workspace => {
                        set(&self.ws_name, "Harbor Studio", cx);
                        set(&self.ws_slug, "harbor-studio", cx);
                    }
                    Step::Team => {
                        set(&self.team_name, "Engineering", cx);
                        set(&self.team_key, "ENG", cx);
                    }
                    Step::Invite => set(&self.invites, "robin@harbor.test, noor@harbor.test", cx),
                    _ => {}
                },
                "loading" => self.busy = true,
                "error" => {
                    self.error = Some(match self.step {
                        Step::Code => (Field::Code, t(i18n::AUTH_CODE_REFUSED).into()),
                        Step::Link => (Field::Link, t(i18n::AUTH_LINK_REFUSED).into()),
                        Step::Join => (Field::JoinCode, "Invalid or expired invitation.".into()),
                        Step::Workspace => (Field::WsSlug, "That URL is already taken.".into()),
                        Step::Team => (Field::TeamKey, "Use 2 to 5 letters.".into()),
                        Step::Invite => (Field::Invites, "\"nick@\" is not a valid email.".into()),
                        _ => (Field::Email, t(i18n::AUTH_EMAIL_REQUIRED).into()),
                    })
                }
                "banner" => self.banner = Some("Too many attempts. Try again in a minute.".into()),
                "resend" => {
                    self.expired = true;
                    self.resend_at = Some(Instant::now());
                }
                "server" => self.show_server = true,
                "remote" => self.set_server("https://tracklet.example.com", cx),
                _ => {}
            }
        }
        cx.notify();
    }
}

/// Step shown by a capture route (`auth-email`, `onboarding-team`, ...), if it is one of ours.
pub fn capture_step(route: &str) -> Option<Step> {
    Some(match route {
        "auth-landing" => Step::Landing,
        "auth-email" => Step::Email,
        "auth-code" => Step::Code,
        "auth-link" => Step::Link,
        "onboarding-join" => Step::Join,
        "onboarding-welcome" => Step::Welcome,
        "onboarding-workspace" => Step::Workspace,
        "onboarding-team" => Step::Team,
        "onboarding-invite" => Step::Invite,
        "onboarding-command" => Step::Command,
        "onboarding-shortcuts" => Step::Shortcuts,
        "onboarding-ready" => Step::Ready,
        _ => return None,
    })
}

/// `--capture` for the auth routes: no shell and no fixture workspace, just the screen.
#[cfg(not(target_family = "wasm"))]
pub fn capture_run(cx: &mut App, args: crate::capture::Args, step: Step) {
    use gpui::{AppContext as _, Bounds, WindowBounds, WindowOptions, point, size};
    // Captures are in English wherever they run, unless a language is asked for.
    crate::i18n::choose(&Vec::from_iter(std::env::var("TRACKLET_LANG").ok()));
    ui::init(cx);
    crate::keymap::install(cx);
    let theme = if args.theme == "light" {
        ui::Theme::light()
    } else {
        ui::Theme::dark()
    };
    ui::set_theme(theme, cx);
    let bounds = Bounds::new(
        point(px(-30000.), px(-30000.)),
        size(px(args.size.0), px(args.size.1)),
    );
    let state = args.state.clone();
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let mut v = AuthView::new(step, false, window, cx);
                    v.apply_capture_state(state.as_deref().unwrap_or(""), cx);
                    // Captures show the screen at rest: no focus ring or caret.
                    window.focus(&v.focus, cx);
                    v
                })
            },
        )
        .expect("open window");
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(1200))
            .await;
        // The app icon is decoded after the first frame, and an offscreen window gets no frames
        // of its own.
        for _ in 0..2 {
            let _ = cx.update_window(window.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
        }
        let ok = window
            .update(cx, |_, window, _| match window.render_to_image() {
                Ok(img) => {
                    img.save(&args.out).is_ok()
                        && !crate::capture::is_blank(&args.out)
                        && crate::capture::rescale(&args.out, img.width(), args.size.0, args.scale)
                }
                Err(e) => {
                    eprintln!("render_to_image: {e:#}");
                    false
                }
            })
            .unwrap_or(false);
        eprintln!("capture {}: {}", args.out, if ok { "ok" } else { "FAILED" });
        cx.update(|cx| cx.quit());
        if !ok {
            std::process::exit(2);
        }
    })
    .detach();
}
