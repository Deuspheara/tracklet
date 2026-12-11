//! Auth/onboarding screen bodies: onboarding invite.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Invite step.
    pub(crate) fn render_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let mut col = self.render_form_head(
            i18n::t(i18n::MAC_ONBOARDING_INVITE_YOUR_TEAMMATES),
            i18n::t(i18n::MAC_ONBOARDING_TRACKLET_IS_BETTER_TOGETHER_ADD_THE),
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label(i18n::t(i18n::MAC_ONBOARDING_EMAIL), cx))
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
                    i18n::t(i18n::MAC_ONBOARDING_SEND_INVITES),
                    Look::Accent,
                    busy,
                    FORM_W,
                    40.,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
            .child(div().h(px(20.)))
            .child(
                text_link(
                    "invite-skip",
                    i18n::t(i18n::MAC_ONBOARDING_SKIP_FOR_NOW),
                    cx,
                )
                .on_click(
                    cx.listener(|this, _: &ClickEvent, w, cx| this.goto(Step::Command, w, cx)),
                ),
            )
    }
}
