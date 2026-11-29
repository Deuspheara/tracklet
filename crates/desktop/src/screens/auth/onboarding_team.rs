//! Auth/onboarding screen bodies: onboarding team.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Team step.
    pub(crate) fn render_team(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let mut col = self.render_form_head(
            "Create your first team",
            "Teams own issues and workflow. The key prefixes every issue identifier, like ENG-1.",
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label("Team name", cx))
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
            .child(self.render_label("Identifier", cx))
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
                    "Create team",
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
                text_link("team-back", "Back", cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.back(w, cx))),
            )
    }
}
