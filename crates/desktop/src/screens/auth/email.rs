//! Auth/onboarding screen bodies: email.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n::{self, t};
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};
use ui::theme;

impl AuthView {
    /// Body column of the Email step.
    pub(crate) fn render_email(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let th = theme(cx);
        let c = th.colors;
        let busy = self.busy;
        let mut col = div()
            .pt(px(3.))
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_logo())
            .child(self.render_heading(t(i18n::AUTH_EMAIL_TITLE), cx))
            .children(self.render_server_line(cx))
            .child(div().h(px(22.)));
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col = col
            .child(self.render_field(
                "email-field",
                &self.email,
                Field::Email,
                COL_W - 4.,
                45.,
                None,
                false,
                window,
                cx,
            ))
            .child(div().h(px(16.)))
            .child(
                action_button(
                    "send-link",
                    t(i18n::AUTH_EMAIL_SUBMIT),
                    Look::Neutral,
                    busy,
                    COL_W - 4.,
                    47.5,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
            .child(div().h(px(34.2)))
            .child(
                text_link("back-login", t(i18n::AUTH_BACK), cx)
                    .text_size(th.text.body)
                    .text_color(c.text)
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, w, cx| this.goto(Step::Landing, w, cx)),
                    ),
            );
        if self.dev_login {
            col = col.child(
                text_link("dev-login", t(i18n::AUTH_EMAIL_DEV_LOGIN), cx)
                    .mt(px(40.))
                    .text_color(c.text_quaternary)
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        let e = this.email.read(cx).text().trim().to_string();
                        if !valid_email(&e) {
                            this.error = Some((Field::Email, t(i18n::AUTH_EMAIL_FIRST).into()));
                        } else {
                            this.busy = true;
                            cx.emit(AuthEvent::DevLogin { email: e });
                        }
                        cx.notify();
                    })),
            );
        }
        col
    }
}
