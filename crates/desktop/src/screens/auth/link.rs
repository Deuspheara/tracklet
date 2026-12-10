//! Auth/onboarding screen bodies: the confirmation of an emailed sign-in link. It names the
//! account the link belongs to, because anyone can send a link.
//!
//! Owns: `render_link` on `AuthView`.
//! Entry points: `AuthView::render_link` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n::{self, t};
use gpui::{
    AnyElement, ClickEvent, Context, Div, IntoElement, ParentElement, Styled, div, prelude::*, px,
};
use ui::theme;

impl AuthView {
    /// Body column of the Link step.
    pub(crate) fn render_link(&mut self, cx: &mut Context<Self>) -> Div {
        let c = theme(cx).colors;
        let email = self.link.as_ref().and_then(|l| l.email.clone());
        let refused = self
            .error
            .as_ref()
            .filter(|(f, _)| *f == Field::Link)
            .map(|(_, m)| m.clone());
        let line = |s: &str| div().child(s.to_string()).into_any_element();
        let lines: Vec<AnyElement> = match (&refused, &email) {
            (Some(m), _) => vec![
                div()
                    .text_color(c.danger)
                    .child(m.clone())
                    .into_any_element(),
            ],
            (None, Some(email)) => vec![
                line(t(i18n::AUTH_LINK_OPENED)),
                div()
                    .text_color(c.text)
                    .child(email.clone())
                    .into_any_element(),
                div()
                    .mt(px(12.))
                    .child(t(i18n::AUTH_LINK_ONLY_IF_ASKED))
                    .into_any_element(),
            ],
            (None, None) if self.busy => vec![line(t(i18n::AUTH_LINK_CHECKING))],
            (None, None) => vec![line(t(i18n::AUTH_LINK_UNCHECKED))],
        };
        let mut col = div()
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_logo())
            .child(self.render_heading(t(i18n::AUTH_LINK_HEADING), cx))
            .child(self.render_paragraph(lines, cx))
            .children(self.render_server_line(cx))
            .child(div().h(px(32.)));
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        let button = match &refused {
            Some(_) => action_button(
                "link-new",
                t(i18n::AUTH_LINK_SEND_NEW),
                Look::Accent,
                false,
                COL_W,
                49.,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.goto(Step::Email, w, cx))),
            None => action_button(
                "link-confirm",
                if email.is_some() || self.busy {
                    t(i18n::AUTH_SIGN_IN)
                } else {
                    t(i18n::AUTH_LINK_TRY_AGAIN)
                },
                Look::Accent,
                self.busy,
                COL_W,
                49.,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
        };
        col.child(button).child(div().h(px(24.))).child(
            text_link("link-cancel", t(i18n::AUTH_LINK_CANCEL), cx).on_click(cx.listener(
                |this, _: &ClickEvent, w, cx| {
                    this.busy = false;
                    this.back(w, cx)
                },
            )),
        )
    }
}
