//! Settings mutations shared by all pages: navigation, seeding, prefs, submit/confirm, workspace/profile saves.
//!
//! Owns: `impl Tracklet` settings_* controller methods.
//! Entry points: `settings_go`, `settings_submit`, `settings_set_pref`.
//! Depends on: `state`, `api_client`.
use super::*;
use crate::i18n;
use std::collections::HashSet;

impl Tracklet {
    /// Settings go.
    pub fn open_settings_page(
        &mut self,
        page: SettingsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings.dialog = None;
        self.settings.menu = None;
        self.settings.error = None;
        self.settings.team_sel = None;
        // A key made earlier is not shown again.
        self.settings.connect.forget_key();
        self.forget_jira_token(cx);
        self.set_view(View::Settings(page), window, cx);
        self.settings_seed(cx);
        if page == SettingsPage::Connect {
            self.fill_connect_name(true, cx);
        }
    }

    /// Fill the page's inputs from the model.
    pub fn settings_seed(&mut self, cx: &mut Context<Self>) {
        let l = self.lookup.clone();
        let me = l.users.get(&self.me).map(|u| u.name.clone());
        let team = self.settings.team_sel.and_then(|t| l.team(t).cloned());
        let s = &self.settings;
        s.ws_name
            .input
            .update(cx, |i, cx| i.set_text(&l.workspace_name, cx));
        if let Some(n) = me {
            s.prof_name.input.update(cx, |i, cx| i.set_text(&n, cx));
        }
        if let Some(t) = team {
            s.team_name
                .input
                .update(cx, |i, cx| i.set_text(&t.name, cx));
            s.team_key.input.update(cx, |i, cx| i.set_text(&t.key, cx));
        }
        for f in [&s.member_q, &s.label_q] {
            f.input.update(cx, |i, cx| i.set_text("", cx));
        }
        cx.notify();
    }

    /// Called from render: which settings input has keyboard focus (drives the field border).
    pub fn settings_track_focus(&mut self, window: &Window, cx: &App) {
        let s = &mut self.settings;
        for f in [
            &mut s.member_q,
            &mut s.label_q,
            &mut s.invite,
            &mut s.name,
            &mut s.key,
            &mut s.ws_name,
            &mut s.prof_name,
            &mut s.team_name,
            &mut s.team_key,
            &mut s.token_name,
            &mut s.connect_name,
            &mut s.date,
            &mut s.agent_notes,
            &mut s.webhook_url,
            &mut s.agent_prompt,
            &mut s.limit_value,
            &mut s.jira.key,
            &mut s.jira.site,
            &mut s.jira.email,
            &mut s.jira.token,
        ] {
            f.focused = f.input.read(cx).is_focused(window);
        }
    }

    /// Settings toast.
    pub fn settings_toast(&mut self, msg: impl Into<String>) {
        self.toasts.push((msg.into(), Instant::now()));
    }

    /// Settings set pref.
    pub fn settings_set_pref(&mut self, f: impl FnOnce(&mut Prefs), cx: &mut Context<Self>) {
        let was = (
            self.settings.prefs.theme.clone(),
            self.settings.prefs.font.clone(),
        );
        f(&mut self.settings.prefs);
        self.settings.save_prefs();
        // Offscreen, the theme asked on the command line stands until a script changes it.
        if !capturing() || was.0 != self.settings.prefs.theme || was.1 != self.settings.prefs.font {
            apply_appearance(&self.settings.prefs, cx);
        }
        cx.notify();
    }

    /// Settings input event.
    pub(crate) fn settings_input_event(
        &mut self,
        key: &'static str,
        ev: &TextInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            TextInputEvent::Changed { .. } => {
                self.settings.error = None;
                if key == "agent_notes" {
                    let text = self.settings.agent_notes.input.read(cx).text().to_string();
                    self.settings.prefs.agents.instructions = text;
                    self.settings.save_prefs();
                }
                cx.notify();
            }
            TextInputEvent::Submit => {
                if self.settings.dialog.is_some() {
                    self.submit_settings_dialog(cx);
                } else if key == "ws_name" {
                    self.settings_save_workspace(cx);
                } else if key == "prof_name" {
                    self.settings_save_profile(cx);
                } else if key == "team_name" || key == "team_key" {
                    self.settings_save_team(cx);
                } else if key == "agent_prompt" {
                    self.start_agent_run(cx);
                } else if key == "connect_name" {
                    self.create_connect_key(cx);
                }
            }
            TextInputEvent::Cancel => self.settings_input_escape(key, window, cx),
            TextInputEvent::Blur => {}
        }
    }

    /// Esc in a settings input: close the open dialog, else empty a filled search box, else
    /// hand focus back to the app so page shortcuts work again.
    fn settings_input_escape(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let search = match key {
            "member_q" => Some(self.settings.member_q.input.clone()),
            "label_q" => Some(self.settings.label_q.input.clone()),
            _ => None,
        };
        if self.settings.dialog.is_some() || self.settings.menu.is_some() {
            self.close_settings_dialog(cx);
        } else if let Some(q) = search.filter(|q| !q.read(cx).text().is_empty()) {
            q.update(cx, |i, cx| i.set_text("", cx));
            cx.notify();
            return;
        }
        window.focus(&self.focus, cx);
    }

    /// Open a confirm dialog (clears any earlier error or progress).
    pub(crate) fn open_remote_confirm(&mut self, c: Confirm, cx: &mut Context<Self>) {
        self.settings.error = None;
        self.settings.busy = false;
        self.settings.dialog = Some(Dialog::Confirm(c));
        cx.notify();
    }

    /// Settings close dialog.
    pub fn close_settings_dialog(&mut self, cx: &mut Context<Self>) {
        self.settings.dialog = None;
        self.settings.menu = None;
        self.settings.error = None;
        self.settings.busy = false;
        self.forget_jira_token(cx);
        cx.notify();
    }

    /// Enter / primary button of the open dialog.
    pub fn submit_settings_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.settings.dialog.clone() else {
            return;
        };
        match d {
            Dialog::Invite { role } => self.settings_send_invites(role, cx),
            Dialog::Label { id, color } => self.save_label(id, color, cx),
            Dialog::Merge { from, to } => {
                if let Some(to) = to {
                    self.merge_labels(from, to, cx)
                }
            }
            Dialog::State {
                team,
                id,
                kind,
                color,
            } => self.save_workflow_state(team, id, kind, color, cx),
            Dialog::Team { parent, inherits } => self.create_team(parent, inherits, cx),
            Dialog::Recurrence { team, id, cadence } => {
                self.submit_recurrence_dialog(team, id, cadence, cx)
            }
            Dialog::Token { agent, scopes } => self.token_create(agent, scopes, cx),
            Dialog::RenameAgent { agent } => self.rename_agent(agent, cx),
            Dialog::Webhook { id, events } => self.submit_webhook_dialog(id, events, cx),
            Dialog::Jira => self.submit_jira_dialog(cx),
            Dialog::AgentLimit(key) => self.submit_agent_limit(key, cx),
            Dialog::Secret { .. } | Dialog::GithubSecret(_) | Dialog::WebhookSecret(_) => {
                self.close_settings_dialog(cx)
            }
            Dialog::Confirm(c) => self.settings_confirm(c, cx),
        }
    }

    fn settings_confirm(&mut self, c: Confirm, cx: &mut Context<Self>) {
        match c {
            Confirm::RemoveMember(u) => self.remove_member(u, cx),
            Confirm::DeleteLabel(l) => self.delete_label(l, cx),
            Confirm::DeleteState(s) => self.delete_workflow_state(s, cx),
            Confirm::DeleteAccount => self.open_account_deletion(cx),
            // Server actions close the dialog themselves once they succeeded.
            c @ (Confirm::RevokeInvite { .. }
            | Confirm::InviteLink { .. }
            | Confirm::RevokeToken { .. }
            | Confirm::DisconnectApp { .. }) => return self.run_remote_confirm(c, cx),
            Confirm::RotateGithubSecret => return self.create_github_secret(true, cx),
            Confirm::DisconnectGithub => return self.disconnect_github(cx),
            Confirm::DisconnectGithubApp { id, .. } => {
                return self.disconnect_github_app(id, cx);
            }
            Confirm::DisconnectConnection { provider, id, .. } => {
                return self.disconnect_connection(provider, id, cx);
            }
            Confirm::RotateWebhookSecret(id) => return self.replace_webhook_secret(id, cx),
            Confirm::DeleteWebhook(id) => return self.remove_webhook(id, cx),
        }
        self.close_settings_dialog(cx);
    }

    /// Account endpoints outside sync; a failure surfaces inline.
    pub(crate) fn settings_api(&self) -> ApiClient {
        #[cfg(test)]
        if let Some(api) = &self.settings.api {
            return api.clone();
        }
        ApiClient::from_sync(&self.sync)
    }

    /// A settings page of this workspace in the web app, for what only the browser does.
    pub(crate) fn web_settings_address(&self, page: &str) -> String {
        let base = self.settings_api().base;
        let here = self.workspace_id();
        match self.nav.workspaces.iter().find(|w| w.id == here) {
            Some(w) => format!("{base}/app/{}/settings/{page}", w.slug),
            None => format!("{base}/app"),
        }
    }

    /// The account is deleted in the browser: that takes a code mailed to its owner.
    pub(crate) fn open_account_deletion(&mut self, cx: &mut Context<Self>) {
        let address = self.web_settings_address("delete-account");
        cx.open_url(&address);
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_CONTINUE_IN_YOUR_BROWSER));
        cx.notify();
    }

    /// The teams this person is in: what a new agent is made a member of. The server refuses
    /// any other.
    pub(crate) fn settings_team_ids(&self) -> Vec<Uuid> {
        let me = Some(self.me);
        let mine: HashSet<Uuid> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::Membership)
                .filter(|r| r.id_field("user_id") == me)
                .filter_map(|r| r.id_field("team_id"))
                .collect()
        });
        let teams = self.lookup.teams.iter().map(|t| t.id);
        teams.filter(|t| mine.contains(t)).collect()
    }

    /// Whether this person may delete the row: what they made, or anything for an admin. Only
    /// for models that carry `creator_id`; the server decides in the end.
    pub(crate) fn may_delete(&self, model: ModelKind, id: Uuid) -> bool {
        self.settings_my_role() >= ROLE_ADMIN
            || self.sync.read(|c| {
                let row = c.pool.get(model, id);
                row.and_then(|r| r.id_field("creator_id")) == Some(self.me)
            })
    }

    /// Issues are deleted in one transaction, so one refusal loses them all.
    pub(crate) fn may_delete_issues(&self, ids: &[Uuid]) -> bool {
        ids.iter().all(|id| self.may_delete(ModelKind::Issue, *id))
    }

    /// Settings my role.
    pub(crate) fn settings_my_role(&self) -> i64 {
        let me = self.me;
        self.sync.read(|c| {
            c.pool
                .all(ModelKind::Membership)
                .filter(|r| r.id_field("user_id") == Some(me) && r.id_field("team_id").is_none())
                .map(|r| r.int("role"))
                .max()
                .unwrap_or(ROLE_ADMIN)
        })
    }

    /// Settings save workspace.
    pub fn settings_save_workspace(&mut self, cx: &mut Context<Self>) {
        let name = self
            .settings
            .ws_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let ws = self.sync.read(|c| c.workspace_id);
        if name.is_empty() || name == self.lookup.workspace_name {
            return;
        }
        let mut f = Fields::new();
        f.insert("name".into(), Value::Str(name));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Workspace,
                id: ws,
                fields: f,
            }],
            cx,
        );
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_WORKSPACE_NAME_SAVED));
    }

    /// Settings save profile.
    pub fn settings_save_profile(&mut self, cx: &mut Context<Self>) {
        let name = self
            .settings
            .prof_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if name.is_empty() {
            return;
        }
        let mut f = Fields::new();
        f.insert("name".into(), Value::Str(name));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::User,
                id: self.me,
                fields: f,
            }],
            cx,
        );
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_PROFILE_SAVED));
    }
}
