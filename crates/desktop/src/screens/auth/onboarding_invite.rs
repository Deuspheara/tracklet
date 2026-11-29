//! Auth/onboarding screen bodies: onboarding invite.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Invite step.
    pub(crate) fn render_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let mut col = self.render_form_head(
            "Invite your teammates",
            "Tracklet is better together. Add the people you work with, separated by commas.",
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label("Email", cx))
            .child(self.render_field(
                "invite-field",
                &self.invites,
                Field::Invites,
                FORM_W,
                84.,
                None,
                false,
                window,
                cx,
            ))
            .child(div().h(px(24.)))
            .child(
                action_button(
                    "invite-send",
                    "Send invites",
                    Look::Accent,
                    busy,
                    FORM_W,
                    40.,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
            .child(div().h(px(20.)))
            .child(text_link("invite-skip", "Skip for now", cx).on_click(
                cx.listener(|this, _: &ClickEvent, w, cx| this.goto(Step::Command, w, cx)),
            ))
    }
}
