//! Auth/onboarding screen bodies: code.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n::{self, fill, t};
use gpui::{
    AnyElement, ClickEvent, Context, Div, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use ui::theme;

impl AuthView {
    /// Body column of the Code step.
    pub(crate) fn render_code(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let th = theme(cx);
        let c = th.colors;
        let busy = self.busy;
        let lines: Vec<AnyElement> = vec![
            div().child(t(i18n::AUTH_CODE_TEMPORARY)).into_any_element(),
            div()
                .child(t(i18n::AUTH_CODE_CHECK_INBOX))
                .into_any_element(),
            div()
                .child(div().text_color(c.text).child(format!("{}.", self.sent_to)))
                .into_any_element(),
        ];
        let mut col = div()
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_logo())
            .child(self.render_heading(t(i18n::AUTH_CODE_TITLE), cx))
            .child(self.render_paragraph(lines, cx))
            .children(self.render_server_line(cx))
            .child(div().h(px(40.)));
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col = col
            .child(self.render_field(
                "code-field",
                &self.code,
                Field::Code,
                COL_W,
                45.,
                None,
                true,
                window,
                cx,
            ))
            .child(div().h(px(16.)))
            .child(
                action_button(
                    "verify",
                    t(i18n::AUTH_CODE_SUBMIT),
                    Look::Accent,
                    busy,
                    COL_W,
                    49.,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
            .child(div().h(px(24.)))
            .child(text_link("back-login", t(i18n::AUTH_BACK), cx).on_click(
                cx.listener(|this, _: &ClickEvent, w, cx| this.goto(Step::Landing, w, cx)),
            ));
        if let Some(rem) = self.resend_remaining() {
            let row = div()
                .mt(px(16.))
                .text_size(th.text.small)
                .text_color(c.text_quaternary);
            col = col.child(if rem > 0 {
                row.child(fill(t(i18n::AUTH_CODE_RESEND_IN), "seconds", rem))
            } else {
                row.flex()
                    .gap(px(6.))
                    .when(!self.expired, |d| d.child(t(i18n::AUTH_CODE_NOT_RECEIVED)))
                    .child(
                        text_link("resend", t(i18n::AUTH_CODE_RESEND), cx)
                            .text_color(c.text_link)
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| this.resend(cx))),
                    )
            });
        }
        col
    }
}
