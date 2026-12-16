//! Capture-only state seeding for `--route settings-<page>` (server lists are seeded, never fetched).
//!
//! Owns: `Tracklet::settings_capture`.
//! Entry points: `settings_capture` (called from `harness::capture`).
//! Depends on: `state`, `remote`.
use super::*;
use crate::services::api_admin::{ApiTokenInfo, PendingInvite};
use crate::services::api_imports::{ImportRun, RunState};

impl Tracklet {
    /// `--capture --route settings-<page> [--state <s>]`. Returns false for other routes.
    pub fn settings_capture(
        &mut self,
        route: &str,
        fixture: &str,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(page) = route.strip_prefix("settings-") else {
            return false;
        };
        let page = match page {
            "workspace" => SettingsPage::Workspace,
            "teams" => SettingsPage::Teams,
            "members" => SettingsPage::Members,
            "labels" => SettingsPage::Labels,
            "templates" => SettingsPage::Templates,
            "account" | "profile" => SettingsPage::Profile,
            "preferences" => SettingsPage::Preferences,
            "tokens" => SettingsPage::Tokens,
            "notifications" => SettingsPage::Notifications,
            "connect" => SettingsPage::Connect,
            "agents" => SettingsPage::AgentActions,
            "connections" => SettingsPage::Connections,
            "github" => SettingsPage::Github,
            "webhooks" => SettingsPage::Webhooks,
            "connected-apps" => SettingsPage::ConnectedApps,
            "subscription" => SettingsPage::Subscription,
            _ => return false,
        };
        self.seed_remote_lists(fixture.starts_with("settings"), state);
        self.open_settings_page(page, window, cx);
        if page == SettingsPage::Github {
            self.github_capture(state);
        }
        if page == SettingsPage::Connections {
            self.connections_capture(state);
            if state.is_none() {
                self.webhooks_capture(None, window, cx);
                self.connected_apps_capture(None);
            }
        }
        if page == SettingsPage::Connect {
            self.connect_capture(state, cx);
        }
        if page == SettingsPage::Webhooks {
            self.webhooks_capture(state, window, cx);
        }
        if page == SettingsPage::Subscription {
            self.subscription_capture(state);
        }
        if page == SettingsPage::ConnectedApps {
            self.connected_apps_capture(state);
        }
        // `slack` and `slack-linked`: the Slack part of the Notifications page.
        if page == SettingsPage::Notifications && matches!(state, Some("slack" | "slack-linked")) {
            let linked = state == Some("slack-linked");
            self.settings.slack = Some(crate::services::api_slack::SlackMine {
                available: true,
                linked,
                account: linked.then(|| "Ada Lovelace".to_string()),
                kinds: if linked { -1 } else { i64::MAX },
            });
        }
        if page == SettingsPage::AgentActions {
            self.agent_actions_capture(state, window, cx);
        }
        match state {
            Some("jira") => {
                self.open_jira_dialog(window, cx);
                let typed = [
                    (&self.settings.jira.key, "ENG"),
                    (&self.settings.jira.site, "https://acme.atlassian.net"),
                    (&self.settings.jira.email, "ada@acme.test"),
                    (&self.settings.jira.token, "sample-token"),
                ]
                .map(|(f, text)| (f.input.clone(), text));
                for (input, text) in typed {
                    input.update(cx, |i, cx| i.set_text(text, cx));
                }
            }
            Some("invite") => self.open_invite(window, cx),
            Some("labels-new") => self.open_label_dialog(None, None, window, cx),
            Some("labels-empty") => self
                .settings
                .label_q
                .input
                .update(cx, |i, cx| i.set_text("zzqx", cx)),
            Some("members-empty") => self
                .settings
                .member_q
                .input
                .update(cx, |i, cx| i.set_text("6178461341", cx)),
            Some("team-states") | Some("state-edit") => {
                self.settings.team_sel = self.lookup.teams.first().map(|t| t.id);
                self.settings_seed(cx);
                if state == Some("state-edit")
                    && let Some(team) = self.settings.team_sel
                {
                    let sid = self
                        .lookup
                        .states_by_team
                        .get(&team)
                        .and_then(|v| v.get(2))
                        .copied();
                    self.open_state_dialog(team, sid, window, cx);
                }
            }
            Some("team-new-sub") => {
                self.open_team_dialog(window, cx);
                let parent = self.lookup.teams.first().map(|t| t.id);
                self.settings.dialog = Some(Dialog::Team {
                    parent,
                    inherits: model::INHERIT_ALL,
                });
            }
            Some("team-recurring" | "recurrence-edit") => {
                let team = self.lookup.teams.first().map(|t| t.id);
                self.settings.team_sel = team;
                self.settings_seed(cx);
                if let Some(team) = team {
                    let ids: Vec<Uuid> = self.sync.read(|c| {
                        let of_team = c.pool.by_index(ModelKind::Issue, "team_id", team);
                        let mut v: Vec<Uuid> = of_team.map(|r| r.id).collect();
                        v.sort();
                        v
                    });
                    for (issue, cadence) in ids.into_iter().zip([(1, 1), (2, 3)]) {
                        self.make_recurring(issue, cadence, cx);
                    }
                    self.toasts.clear();
                    let first = self.recurrences(team).first().map(|r| r.id);
                    if let Some(id) = first.filter(|_| state == Some("recurrence-edit")) {
                        self.open_recurrence_dialog(team, id, window, cx);
                    }
                }
            }
            Some("account-delete") => self.open_remote_confirm(Confirm::DeleteAccount, cx),
            Some("email-on") => self.set_email_prefs(|p| p.enabled = true, cx),
            Some("team-new") => self.open_team_dialog(window, cx),
            Some("token-new") => self.open_token_dialog(window, cx),
            Some("invite-revoke" | "invite-link") => {
                if let Some(i) = self.settings.invites.items.first().cloned() {
                    let (id, email) = (i.id, i.email);
                    let c = if state == Some("invite-link") {
                        Confirm::InviteLink { id, email }
                    } else {
                        Confirm::RevokeInvite { id, email }
                    };
                    self.open_remote_confirm(c, cx);
                }
            }
            Some("agent-rename") => {
                if let Some(t) = self.settings.tokens.items.first().cloned() {
                    self.open_agent_rename(&t, window, cx);
                }
            }
            Some("token-revoke") => {
                if let Some(t) = self.settings.tokens.items.first().cloned() {
                    self.open_remote_confirm(
                        Confirm::RevokeToken {
                            id: t.id,
                            name: t.name,
                            agent: t.agent,
                        },
                        cx,
                    );
                }
            }
            Some("team-estimate") => {
                self.settings.team_sel = self.lookup.teams.first().map(|t| t.id);
                self.settings_seed(cx);
                if let Some(team) = self.settings.team_sel {
                    self.set_team_estimate_scale(team, crate::app::EstimateScale::TShirt, cx);
                }
                self.toasts.clear();
            }
            Some("members-menu") => {
                let u = self.lookup.users.keys().copied().min();
                self.settings.menu = u.map(Menu::Member);
            }
            Some("labels-menu") => {
                let l = self.lookup.labels.values().map(|l| l.id).min();
                self.settings.menu = l.map(Menu::Label);
            }
            Some("label-delete") => {
                if let Some(l) = self.lookup.labels.values().map(|l| l.id).min() {
                    self.settings.dialog = Some(Dialog::Confirm(Confirm::DeleteLabel(l)));
                }
            }
            Some("label-merge") => {
                let mut ids: Vec<Uuid> = self.lookup.labels.keys().copied().collect();
                ids.sort();
                if let Some(l) = ids.first() {
                    self.settings.dialog = Some(Dialog::Merge {
                        from: *l,
                        to: ids.get(1).copied(),
                    });
                }
            }
            _ => {}
        }
        true
    }

    /// Fixed server answers for the offscreen captures.
    fn seed_remote_lists(&mut self, reference: bool, state: Option<&str>) {
        let now = display_now_ms();
        let day = 86_400_000;
        let invite = |n: u128, email: &str, role: i64, age: i64| PendingInvite {
            id: Uuid::from_u128(n),
            email: email.into(),
            role,
            created_at: now - age * day,
            expires_at: now + (7 - age) * day,
            invited_by: Some("Ada".into()),
        };
        let emails = if reference {
            ["account@harbor.test", "robin.sato@example.com"]
        } else {
            ["nina@acme.test", "omar@acme.test"]
        };
        let seq = self.settings.invites.begin();
        self.settings.invites.finish(
            seq,
            Ok(vec![
                invite(1, emails[0], ROLE_ADMIN, 1),
                invite(2, emails[1], ROLE_MEMBER, 4),
            ]),
        );
        let token =
            |n: u128, name: &str, agent: bool, scopes: &str, used: Option<i64>| ApiTokenInfo {
                id: Uuid::from_u128(n),
                name: name.into(),
                agent,
                scopes: scopes.into(),
                owner: if agent { name.into() } else { "Ada".into() },
                agent_id: agent.then(|| Uuid::from_u128(100 + n)),
                agent_name: agent.then(|| "Triage bot".into()),
                created_at: now - (n as i64) * 9 * day,
                last_used_at: used.map(|ms| now - ms),
            };
        let rows = vec![
            token(
                1,
                "triage-bot",
                true,
                "read write comment",
                Some(4 * 60_000),
            ),
            token(2, "Release notes script", false, "read", Some(3 * day)),
            token(3, "CI importer", false, "read write", None),
        ];
        let seq = self.settings.tokens.begin();
        self.settings.tokens.finish(
            seq,
            match state {
                Some("tokens-empty") => Ok(vec![]),
                Some("tokens-error") => Err("cannot reach the server".into()),
                _ => Ok(rows),
            },
        );
        if state == Some("tokens-error") {
            self.settings.tokens.items.clear();
        }
        let run = |csv, project: &str, state, issues, age: i64, report: &[&str]| ImportRun {
            csv,
            project: project.into(),
            state,
            issues,
            report: report.iter().map(|l| l.to_string()).collect(),
            created_at: now - age,
        };
        let seq = self.settings.jira.runs.begin();
        self.settings.jira.runs.finish(
            seq,
            Ok(vec![
                run(false, "ENG", RunState::Running, 120, 60_000, &[]),
                run(
                    true,
                    "OPS",
                    RunState::Done,
                    342,
                    2 * day,
                    &["3 people came in without accounts."],
                ),
                run(
                    false,
                    "WEB",
                    RunState::Failed,
                    0,
                    5 * day,
                    &["Jira refused the token."],
                ),
            ]),
        );
    }
}
