//! Auth/onboarding screen bodies: onboarding workspace.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use crate::i18n;
use gpui::{ClickEvent, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};

impl AuthView {
    /// Body column of the Workspace step.
    pub(crate) fn render_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let back = if self.from_app {
            i18n::t(i18n::MAC_ONBOARDING_CANCEL)
        } else {
            i18n::t(i18n::MAC_ONBOARDING_BACK)
        };
        let mut col = self.render_form_head(
            i18n::t(i18n::MAC_ONBOARDING_CREATE_ANEW_WORKSPACE),
            i18n::t(i18n::MAC_ONBOARDING_WORKSPACES_ARE_SHARED_ENVIRONMENTS_WHERE_YOUR),
            cx,
        );
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(self.render_label(i18n::t(i18n::MAC_ONBOARDING_WORKSPACE_NAME), cx))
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
            .child(self.render_label(i18n::t(i18n::MAC_ONBOARDING_WORKSPACE_URL), cx))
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
                    i18n::t(i18n::MAC_ONBOARDING_CREATE_WORKSPACE),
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
