//! Sign-in and first-run onboarding screens (landing, email, code, browser, link, join, welcome, workspace, team, invite, tutorial).
//!
//! `AuthView` owns the form state and validation and emits `AuthEvent`s; `root` performs the network calls
//! and answers with `link_sent` / `link_preview` / `fail` / `workspace_created` / `invites_done`.
//! Owns: Rendering of the auth steps; no app shell.
//! Entry points: `AuthView`, `AuthEvent`, `Step` (used by `root`), `capture_step`/`capture_run` (used by `harness::capture`).
//! Depends on: `state` (form data), `actions` and `sign_in` (behaviour), `widgets`, one file per step.

mod actions;
mod browser;
mod capture_steps;
mod code;
mod email;
mod landing;
mod link;
mod onboarding_invite;
mod onboarding_join;
mod onboarding_team;
mod onboarding_workspace;
mod sign_in;
mod state;
mod tutorial;
mod widgets;

use crate::i18n::{self, t};
#[cfg(not(target_family = "wasm"))]
pub use capture_steps::{capture_run, capture_step};
use gpui::{
    ClickEvent, Context, Div, IntoElement, KeyDownEvent, ParentElement, Render, SharedString,
    Styled, Window, div, prelude::*, px,
};
#[cfg(test)]
pub use state::Field;
#[cfg(test)]
pub(crate) use state::invite_code_from;
use state::*;
pub use state::{AuthEvent, AuthView, Step};
use ui::{Pressable as _, icon, motion, theme};

impl Render for AuthView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = theme(cx);
        let c = th.colors;
        let h = f32::from(window.viewport_size().height);
        let step = self.step;
        let top = (h * TOP_FRAC).round();

        let body: Div = match step {
            Step::Landing => self.render_landing(window, cx),
            Step::Email => self.render_email(window, cx),
            Step::Code => self.render_code(window, cx),
            Step::Browser => self.render_browser(cx),
            Step::Link => self.render_link(cx),
            Step::Join => self.render_join(window, cx),
            Step::Welcome => self.render_welcome(window, cx),
            Step::Workspace => self.render_workspace(window, cx),
            Step::Team => self.render_team(window, cx),
            Step::Invite => self.render_invite(window, cx),
            Step::Command => self.render_command(window, cx),
            Step::Shortcuts => self.render_shortcuts(window, cx),
            Step::Ready => self.render_ready(window, cx),
        };

        let pad_top = match step {
            Step::Command | Step::Shortcuts => (h * 0.2).round() + 16.,
            Step::Ready => (h * 0.3).round(),
            Step::Join | Step::Workspace | Step::Team | Step::Invite => (h * 0.2).round(),
            _ => top - if step == Step::Welcome { 2. } else { 0. },
        };
        let bg = if step.is_tutorial() {
            c.window
        } else {
            c.canvas
        };
        let mut root = div()
            .id("auth-root")
            .key_context("Auth")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| this.on_key(ev, w, cx)))
            .relative()
            .size_full()
            .bg(bg)
            // Welcome: vertical gradient canvas -> window like the reference.
            .when(step == Step::Welcome, |d| {
                d.bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(c.canvas, 0.),
                    gpui::linear_color_stop(c.window, 0.45),
                ))
            })
            .text_color(c.text)
            .font_family(ui::FONT_UI)
            .text_size(th.text.body)
            .flex()
            .flex_col()
            .items_center()
            .pt(px(pad_top))
            .child(ui::enter(
                body,
                SharedString::from(format!("auth-step-{step:?}")),
                motion::BASE,
                |el, d| el.opacity(d),
            ));
        // Back to Tracklet / signed-in-as corners need listeners, so build them here.
        let corners = self.render_corners(cx);
        if !corners.is_empty() {
            root = root.child(
                div()
                    .id("back-app")
                    .pressable(t(i18n::AUTH_BACK_TO_APP))
                    .absolute()
                    .top(px(widgets::CORNER_TOP))
                    .left(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(th.text.small)
                    .text_color(c.text_tertiary)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(c.text))
                    .child(icon("chevron-left", 12., c.text_tertiary))
                    .child(t(i18n::AUTH_BACK_TO_APP))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, w, cx| this.goto(Step::Landing, w, cx)),
                    ),
            );
            for el in corners {
                root = root.child(el);
            }
        }
        if let Some(p) = self.render_pagination(cx) {
            root = root.child(p);
        }
        root
    }
}
