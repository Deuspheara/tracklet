//! Auth/onboarding screen bodies: landing.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n::{self, t};
use crate::services::server_url;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Landing step.
    pub(crate) fn render_landing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut col = div()
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_logo())
            .child(self.render_heading(t(i18n::AUTH_LANDING_TITLE), cx))
            .children(self.render_server_line(cx))
            .child(div().h(px(22.)));
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col = col.child(
            action_button(
                "landing-email",
                t(i18n::AUTH_EMAIL_SUBMIT),
                Look::Accent,
                false,
                COL_W,
                49.,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
        );
        // Not while another server's address is being typed: the answer was about this one.
        if self.browser_sign_in && !self.show_server {
            col = col.child(div().h(px(12.))).child(
                action_button(
                    "landing-passkey",
                    t(i18n::AUTH_PASSKEY_BUTTON),
                    Look::Neutral,
                    false,
                    COL_W,
                    49.,
                    cx,
                )
                .on_click(
                    cx.listener(|_, _: &ClickEvent, _w, cx| cx.emit(AuthEvent::BrowserSignIn)),
                ),
            );
        }
        if self.show_server {
            col = col.child(div().h(px(12.))).child(self.render_field(
                "server-field",
                &self.server,
                Field::Server,
                COL_W,
                45.,
                None,
                false,
                window,
                cx,
            ));
        }
        // A browser talks to the site that served it: there is no other server to choose.
        if crate::platform::WEB {
            return col;
        }
        col.child(div().h(px(24.))).child(
            text_link(
                "landing-server",
                if self.show_server {
                    t(i18n::AUTH_LANDING_DEFAULT_SERVER)
                } else {
                    t(i18n::AUTH_LANDING_SELF_HOSTED)
                },
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.show_server = !this.show_server;
                this.error = None;
                if this.show_server {
                    crate::app::focus_input(&this.server, w, cx);
                } else {
                    this.server.update(cx, |i, cx| i.set_text("", cx));
                    cx.emit(AuthEvent::SetServer(server_url::DEFAULT_SERVER.into()));
                }
                cx.notify();
            })),
        )
    }
}
