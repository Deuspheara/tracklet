//! Auth/onboarding screen bodies: landing.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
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
            .child(self.render_heading("Log in to Tracklet", cx))
            .children(self.render_server_line(cx))
            .child(div().h(px(22.)));
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col = col.child(
            action_button(
                "landing-email",
                "Continue with email",
                Look::Accent,
                false,
                COL_W,
                49.,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
        );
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
                    "Use the default server"
                } else {
                    "Connect to a self-hosted server"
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
