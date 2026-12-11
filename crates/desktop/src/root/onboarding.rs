//! Workspace onboarding of a signed-in account: accepting an invitation, creating another
//! workspace from the running app (and backing out of it).
//!
//! Owns: `Root::{join_workspace, start_new_workspace, cancel_new_workspace}`.
//! Entry points: `Root::on_auth`, `Root::on_app_event`.
//! Depends on: `session` (connect).
use super::auth::Step;
use super::{Root, stage::Stage};
use crate::i18n;
use gpui::{Context, Window};
use uuid::Uuid;

impl Root {
    /// `POST /invitations/accept` with the pending session, then open the joined workspace.
    pub(super) fn join_workspace(
        &mut self,
        code: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let token = self.token.clone();
        let accepted = code.clone();
        let f = self.post_as(
            "/invitations/accept",
            serde_json::json!({ "token": code }),
            token,
        );
        let auth = self.auth.clone();
        cx.spawn_in(window, async move |this, cx| {
            let r = f.await;
            let _ = this.update_in(cx, |t, window, cx| {
                let joined = r.and_then(|j| {
                    j["workspace_id"]
                        .as_str()
                        .and_then(|s| s.parse::<Uuid>().ok())
                        .ok_or_else(|| {
                            i18n::t(i18n::MAC_ONBOARDING_UNEXPECTED_ANSWER_FROM_THE_SERVER)
                                .to_string()
                        })
                });
                match (joined, t.token.clone()) {
                    (Ok(ws), Some(token)) => {
                        // The same link opened meanwhile has nothing left to ask.
                        t.opens.discard_invite(&accepted);
                        t.stage = Stage::Connecting;
                        t.connect(token, Some(ws), window, cx);
                        cx.notify();
                    }
                    (Err(e), _) => auth.update(cx, |a, cx| a.fail(e, cx)),
                    (_, None) => auth.update(cx, |a, cx| a.goto(Step::Landing, window, cx)),
                }
            });
        })
        .detach();
    }

    /// "Create workspace" from the running app: it is kept aside so Cancel returns to it.
    pub(super) fn start_new_workspace(
        &mut self,
        token: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.token = Some(token);
        self.new_workspace = None;
        if let Stage::Ready(app) = std::mem::replace(&mut self.stage, Stage::Login) {
            self.parked = Some(app);
        }
        self.auth
            .update(cx, |a, cx| a.start_new_workspace(window, cx));
        cx.notify();
    }

    /// Back to the app that was showing before "Create workspace".
    pub(super) fn cancel_new_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(app) = self.parked.take() else {
            return;
        };
        app.read(cx).focus.clone().focus(window, cx);
        self.stage = Stage::Ready(app);
        cx.notify();
    }
}
