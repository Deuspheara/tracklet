//! Auth/onboarding screen bodies: onboarding workspace.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Workspace step.
    pub(crate) fn render_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let back = if self.from_app { "Cancel" } else { "Back" };
        let mut col = self.render_form_head(
            "Create a new workspace",
            "Workspaces are shared environments where your team plans projects, cycles and issues.",
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label("Workspace name", cx))
            .child(self.render_field(
                "ws-name",
                &self.ws_name,
                Field::WsName,
                FORM_W,
                40.,
                None,
                false,
                window,
                cx,
            ))
            .child(div().h(px(18.)))
            .child(self.render_label("Workspace URL", cx))
            .child(self.render_field(
                "ws-slug",
                &self.ws_slug,
                Field::WsSlug,
                FORM_W,
                40.,
                Some("tracklet/"),
                false,
                window,
                cx,
            ))
            .child(div().h(px(24.)))
            .child(
                action_button(
                    "ws-create",
                    "Create workspace",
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
                text_link("ws-back", back, cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.back(w, cx))),
            )
    }
}
