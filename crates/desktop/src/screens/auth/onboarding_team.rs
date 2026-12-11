//! Auth/onboarding screen bodies: onboarding team.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Team step.
    pub(crate) fn render_team(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let mut col = self.render_form_head(
            i18n::t(i18n::MAC_ONBOARDING_CREATE_YOUR_FIRST_TEAM),
            i18n::t(i18n::MAC_ONBOARDING_TEAMS_OWN_ISSUES_AND_WORKFLOW_THE),
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label(i18n::t(i18n::MAC_ONBOARDING_TEAM_NAME), cx))
            .child(self.render_field(
                "team-name",
                &self.team_name,
                Field::TeamName,
                FORM_W,
                40.,
                None,
                false,
                window,
                cx,
            ))
            .child(div().h(px(18.)))
            .child(self.render_label(i18n::t(i18n::MAC_ONBOARDING_IDENTIFIER), cx))
            .child(self.render_field(
                "team-key",
                &self.team_key,
                Field::TeamKey,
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
                    "team-create",
                    i18n::t(i18n::MAC_ONBOARDING_CREATE_TEAM),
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
                text_link("team-back", i18n::t(i18n::MAC_ONBOARDING_BACK), cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.back(w, cx))),
            )
    }
}
