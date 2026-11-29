//! Auth/onboarding screen bodies: join a workspace with an invitation, for a signed-in account
//! that has none yet.
//!
//! Owns: `render_join` on `AuthView`.
//! Entry points: `AuthView::render_join` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};
use ui::theme;

impl AuthView {
    /// Body column of the Join step: paste an invitation, or create a workspace instead.
    pub(crate) fn render_join(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let rule = theme(cx).colors.border_subtle;
        let mut col = self.render_form_head(
            "Join a workspace",
            "Your account is not in a workspace yet. Paste the invitation link or code you received \
             by email; it must have been sent to the address you signed in with.",
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label("Invitation link or code", cx))
            .child(self.render_field(
                "join-code",
                &self.join_code,
                Field::JoinCode,
                FORM_W,
                40.,
                None,
                false,
                window,
                cx,
            ))
            .child(div().h(px(24.)))
            .child(
                action_button(
                    "join-accept",
                    "Join workspace",
                    Look::Accent,
                    busy,
                    FORM_W,
                    40.,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
            .child(div().my(px(20.)).h(px(1.)).bg(rule))
            .child(
                action_button(
                    "join-create",
                    "Create a new workspace",
                    Look::Neutral,
                    false,
                    FORM_W,
                    40.,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                    if !this.busy {
                        this.goto(Step::Welcome, w, cx)
                    }
                })),
            )
            .child(div().h(px(20.)))
            .child(
                text_link("join-signout", "Sign in with another account", cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.sign_out(w, cx))),
            )
    }
}
