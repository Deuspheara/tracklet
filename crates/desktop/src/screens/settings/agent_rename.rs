//! Renaming an agent from the API tokens page (TRK-201): its comments, history, the member list
//! and the delegate picker then show the new name on every client, through sync.
//!
//! Owns: `open_agent_rename`, `render_agent_rename_dialog`, `rename_agent`.
//! Entry points: the pencil of an agent token's row (`tokens`).
//! Depends on: `services::api_admin` (`PATCH /workspaces/{ws}/agents/{id}`), `connect::name_problem`.
use super::connect::name_problem;
use super::*;
use crate::i18n;
use crate::services::api_admin::ApiTokenInfo;

impl Tracklet {
    /// Ask for a new name for the agent `token` acts as, starting from its name now.
    pub(crate) fn open_agent_rename(
        &mut self,
        token: &ApiTokenInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(agent) = token.agent_id else {
            return;
        };
        let now = token
            .agent_name
            .clone()
            .unwrap_or_else(|| token.owner.clone());
        let input = self.settings.name.input.clone();
        input.update(cx, |i, cx| i.set_text(&now, cx));
        self.settings.error = None;
        self.settings.dialog = Some(Dialog::RenameAgent { agent });
        focus_input(&input, window, cx);
        cx.notify();
    }

    fn agent_rename_text(&self, cx: &App) -> String {
        self.settings.name.input.read(cx).text().trim().to_string()
    }

    pub(crate) fn render_agent_rename_dialog(
        &mut self,
        _agent: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.settings.error.clone();
        let name = self.agent_rename_text(cx);
        dialog_card(
            420.,
            i18n::t(i18n::MAC_INTEGRATIONS_RENAME_AGENT),
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(label_text(i18n::t(i18n::MAC_INTEGRATIONS_NAME), cx))
                .child(text_field(
                    "agent-rename",
                    self.settings.name.focused,
                    &self.settings.name.input,
                    None,
                    None,
                    FieldState {
                        error: err.is_some(),
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .children(err.map(|e| field_error(e, cx)))
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(t.text.small)
                        .line_height(px(18.))
                        .text_color(t.colors.text_meta)
                        .child(i18n::t(i18n::MAC_INTEGRATIONS_RENAME_HINT)),
                )
                .child(self.render_dialog_footer(
                    None,
                    i18n::t(i18n::MAC_INTEGRATIONS_RENAME),
                    BtnKind::Primary,
                    name.is_empty(),
                    cx,
                )),
        )
        .into_any_element()
    }

    /// Send the new name; the list shows it at once, and sync brings it everywhere else.
    pub(crate) fn rename_agent(&mut self, agent: Uuid, cx: &mut Context<Self>) {
        let name = self.agent_rename_text(cx);
        if let Some(problem) = name_problem(&name) {
            self.settings.error = Some(problem.into());
            cx.notify();
            return;
        }
        self.settings.busy = true;
        self.settings.error = None;
        let fut = self.settings_api().rename_agent(agent, name);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.busy = false;
                match res {
                    Ok(kept) => {
                        for tk in &mut t.settings.tokens.items {
                            if tk.agent_id == Some(agent) {
                                tk.agent_name = Some(kept.clone());
                            }
                        }
                        t.settings.dialog = None;
                        t.settings_toast(i18n::fill(
                            i18n::t(i18n::MAC_INTEGRATIONS_RENAMED_TO),
                            "name",
                            &kept,
                        ));
                        t.load_tokens(cx);
                    }
                    Err(e) => t.settings.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
