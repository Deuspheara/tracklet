//! Settings screen state: dialogs, menus, text fields and the pages enum helpers.
//!
//! Owns: `Field`, `Confirm`, `Dialog`, `Menu`, `SettingsState`, `SettingsPage::title/icon`, `eid`.
//! Entry points: `SettingsState::new`, `save_prefs`.
//! Depends on: `prefs`, `remote`.
use super::*;
use crate::i18n;
use crate::services::api_admin::{ApiTokenInfo, PendingInvite};
use crate::services::api_connected_apps::ConnectedApp;
use crate::services::api_github::{GithubWebhook, RuleSlot};
use crate::services::api_webhooks::WebhookSecret;

/// `Field` state.
pub struct Field {
    pub input: GEntity<TextInput>,
    pub focused: bool,
}

/// New field.
pub(crate) fn new_field(cx: &mut Context<Tracklet>, placeholder: &str, multi: bool) -> Field {
    Field {
        input: cx.new(|cx| TextInput::new(cx, placeholder.to_string(), multi)),
        focused: false,
    }
}

/// `Confirm` variants.
#[derive(Clone, PartialEq, Debug)]
pub enum Confirm {
    RemoveMember(Uuid),
    DeleteLabel(Uuid),
    DeleteState(Uuid),
    RevokeInvite {
        id: Uuid,
        email: String,
    },
    /// Issue a new invite link (invalidating the earlier code) and copy it.
    InviteLink {
        id: Uuid,
        email: String,
    },
    RevokeToken {
        id: Uuid,
        name: String,
        agent: bool,
    },
    /// Replace the GitHub webhook's secret.
    RotateGithubSecret,
    DisconnectGithub,
    /// Remove the GitHub App from an account.
    DisconnectGithubApp {
        id: Uuid,
        account: String,
    },
    /// Remove a connection of any connector.
    DisconnectConnection {
        provider: String,
        /// The connector's name, to say.
        name: String,
        id: Uuid,
        account: String,
    },
    /// Replace a webhook's signing secret.
    RotateWebhookSecret(Uuid),
    DeleteWebhook(Uuid),
    /// End a connected app's access and webhooks.
    DisconnectApp {
        id: Uuid,
        name: String,
    },
    /// Leave for the web page that deletes the account.
    DeleteAccount,
}

/// `Dialog` variants.
#[derive(Clone, PartialEq, Debug)]
pub enum Dialog {
    Invite {
        role: i64,
    },
    Label {
        id: Option<Uuid>,
        color: String,
    },
    Merge {
        from: Uuid,
        to: Option<Uuid>,
    },
    State {
        team: Uuid,
        id: Option<Uuid>,
        kind: i64,
        color: String,
    },
    /// A new team, under `parent` or on its own.
    Team {
        parent: Option<Uuid>,
        /// `INHERIT_*` bits a sub-team takes.
        inherits: i64,
    },
    Token {
        agent: bool,
        scopes: [bool; 3],
    },
    Secret {
        name: String,
        token: String,
    },
    /// A new name for an agent: what its comments, history and delegations show.
    RenameAgent {
        agent: Uuid,
    },
    /// Edit a recurring issue of a team.
    Recurrence {
        team: Uuid,
        id: Uuid,
        cadence: (i64, i64),
    },
    /// A new GitHub webhook's address and secret, shown once.
    GithubSecret(GithubWebhook),
    /// The address and events of a new webhook (`None`) or of one being edited.
    Webhook {
        id: Option<Uuid>,
        events: [bool; 3],
    },
    /// A webhook's new signing secret, shown once.
    WebhookSecret(WebhookSecret),
    /// An import from Jira.
    Jira,
    /// The new value of one of the agent limits, by its name.
    AgentLimit(&'static str),
    Confirm(Confirm),
}

/// `Menu` variants.
#[derive(Clone, PartialEq, Debug)]
pub enum Menu {
    Member(Uuid),
    Label(Uuid),
    Template(Uuid),
    MemberFilter,
    /// The status one of a team's automatic moves goes to.
    GithubMove(Uuid, RuleSlot),
    /// The actions of a webhook.
    Webhook(Uuid),
    /// Who to add to a team.
    TeamMember(Uuid),
    /// Who may reach pull requests through agents.
    PullAccess,
}

/// `SettingsState` state.
pub struct SettingsState {
    pub prefs: Prefs,
    pub persist: bool,
    pub member_q: Field,
    pub label_q: Field,
    pub invite: Field,
    pub name: Field,
    pub key: Field,
    pub ws_name: Field,
    pub prof_name: Field,
    pub team_name: Field,
    pub team_key: Field,
    pub token_name: Field,
    /// The name of the next key made on the Connect agents page.
    pub connect_name: Field,
    /// The date typed in a dialog.
    pub date: Field,
    /// Standing instructions for coding agents.
    pub agent_notes: Field,
    /// The address typed in the webhook dialog.
    pub webhook_url: Field,
    /// What the agent is asked to do.
    pub agent_prompt: Field,
    /// The value typed in a limit's dialog.
    pub limit_value: Field,
    /// 0 all, 1 admins, 2 members, 3 guests, 4 agents.
    pub member_filter: usize,
    pub sort_desc: bool,
    pub team_sel: Option<Uuid>,
    pub collapsed: BTreeSet<String>,
    pub dialog: Option<Dialog>,
    pub menu: Option<Menu>,
    pub busy: bool,
    pub error: Option<String>,
    /// Pending invitations of the workspace (admins).
    pub invites: Remote<PendingInvite>,
    pub tokens: Remote<ApiTokenInfo>,
    /// The apps the person connected to this workspace.
    pub connected_apps: Remote<ConnectedApp>,
    /// The account's plan, credits and storage; one row once read, `None` when the server is
    /// too old to say.
    pub billing: Remote<Option<crate::services::api_billing::Billing>>,
    /// The person's own Slack link (Notifications page); `None` until read or when unknown.
    pub slack: Option<crate::services::api_slack::SlackMine>,
    pub github: GithubSettings,
    pub connections: ConnectionsSettings,
    pub connect: ConnectSettings,
    pub webhooks: WebhookSettings,
    pub agents: AgentActions,
    pub jira: JiraSettings,
    /// Off in captures and tests, which seed the lists instead of calling a server.
    pub remote_enabled: bool,
    /// Tests point the pages at a stand-in server.
    #[cfg(test)]
    pub api: Option<crate::api_client::ApiClient>,
    pub _subs: Vec<Subscription>,
}

impl SettingsState {
    /// New.
    pub fn new(window: &mut Window, cx: &mut Context<Tracklet>) -> SettingsState {
        // Tests must never read or overwrite the user's own preferences file.
        let persist = !capturing() && !cfg!(test);
        let prefs: Prefs = if persist {
            saved_prefs().unwrap_or_default()
        } else {
            Prefs::default()
        };
        if persist {
            apply_appearance(&prefs, cx);
        }
        let mut s = SettingsState {
            prefs,
            persist,
            member_q: new_field(
                cx,
                i18n::t(i18n::MAC_SETTINGS_SEARCH_BY_NAME_OR_EMAIL),
                false,
            ),
            label_q: new_field(cx, i18n::t(i18n::MAC_SETTINGS_FILTER_BY_NAME), false),
            invite: new_field(cx, "email@example.com, email2@example.com...", true),
            name: new_field(cx, i18n::t(i18n::MAC_SETTINGS_NAME), false),
            key: new_field(cx, i18n::t(i18n::MAC_SETTINGS_KEY), false),
            ws_name: new_field(cx, i18n::t(i18n::MAC_SETTINGS_WORKSPACE_NAME), false),
            prof_name: new_field(cx, i18n::t(i18n::MAC_SETTINGS_YOUR_NAME), false),
            team_name: new_field(cx, i18n::t(i18n::MAC_SETTINGS_TEAM_NAME), false),
            team_key: new_field(cx, i18n::t(i18n::MAC_SETTINGS_KEY2), false),
            token_name: new_field(cx, i18n::t(i18n::MAC_SETTINGS_TOKEN_NAME), false),
            connect_name: new_field(
                cx,
                i18n::t(i18n::MAC_SETTINGS_FOR_EXAMPLE_HOMECONTROL_APP),
                false,
            ),
            date: new_field(cx, i18n::t(i18n::MAC_SETTINGS_YYYY_MM_DD), false),
            agent_notes: new_field(
                cx,
                i18n::t(i18n::MAC_SETTINGS_FOR_EXAMPLE_WORK_ON_ABRANCH),
                true,
            ),
            webhook_url: new_field(cx, "https://example.com/tracklet", false),
            agent_prompt: new_field(
                cx,
                i18n::t(i18n::MAC_SETTINGS_LINK_PULL_REQUEST_OWNER_REPOSITORY12),
                true,
            ),
            limit_value: new_field(cx, i18n::t(i18n::MAC_SETTINGS_THE_DEFAULT), false),
            member_filter: 0,
            sort_desc: false,
            team_sel: None,
            collapsed: BTreeSet::new(),
            dialog: None,
            menu: None,
            busy: false,
            error: None,
            invites: Default::default(),
            tokens: Default::default(),
            connected_apps: Default::default(),
            billing: Default::default(),
            slack: None,
            github: Default::default(),
            connections: Default::default(),
            connect: Default::default(),
            webhooks: Default::default(),
            agents: Default::default(),
            jira: JiraSettings::new(cx),
            remote_enabled: persist && !cfg!(test),
            #[cfg(test)]
            api: None,
            _subs: vec![],
        };
        let all: [(&'static str, GEntity<TextInput>); 20] = [
            ("member_q", s.member_q.input.clone()),
            ("label_q", s.label_q.input.clone()),
            ("invite", s.invite.input.clone()),
            ("name", s.name.input.clone()),
            ("key", s.key.input.clone()),
            ("ws_name", s.ws_name.input.clone()),
            ("prof_name", s.prof_name.input.clone()),
            ("team_name", s.team_name.input.clone()),
            ("team_key", s.team_key.input.clone()),
            ("token_name", s.token_name.input.clone()),
            ("connect_name", s.connect_name.input.clone()),
            ("date", s.date.input.clone()),
            ("agent_notes", s.agent_notes.input.clone()),
            ("webhook_url", s.webhook_url.input.clone()),
            ("agent_prompt", s.agent_prompt.input.clone()),
            ("limit_value", s.limit_value.input.clone()),
            ("jira_key", s.jira.key.input.clone()),
            ("jira_site", s.jira.site.input.clone()),
            ("jira_email", s.jira.email.input.clone()),
            ("jira_token", s.jira.token.input.clone()),
        ];
        for (key, input) in all {
            s._subs.push(cx.subscribe_in(
                &input,
                window,
                move |this: &mut Tracklet, _, ev: &TextInputEvent, window, cx| {
                    this.settings_input_event(key, ev, window, cx)
                },
            ));
        }
        let notes = s.prefs.agents.instructions.clone();
        s.agent_notes
            .input
            .update(cx, |i, cx| i.set_text(&notes, cx));
        s
    }

    /// Save prefs.
    pub fn save_prefs(&self) {
        if !self.persist {
            return;
        }
        if let Some(p) = prefs_path() {
            let _ = crate::platform::fs::create_dir_all(p.parent().unwrap());
            if let Ok(b) = serde_json::to_vec_pretty(&self.prefs) {
                let _ = crate::platform::fs::write(p, b);
            }
        }
    }
}

impl SettingsPage {
    /// Title.
    pub(crate) fn title(self) -> &'static str {
        match self {
            SettingsPage::Preferences => i18n::t(i18n::MAC_SETTINGS_PREFERENCES),
            SettingsPage::Profile => i18n::t(i18n::MAC_SETTINGS_PROFILE),
            SettingsPage::Notifications => i18n::t(i18n::MAC_SETTINGS_NOTIFICATIONS),
            SettingsPage::Connect => i18n::t(i18n::MAC_SETTINGS_CONNECT_AGENTS),
            SettingsPage::AgentActions => i18n::t(i18n::MAC_SETTINGS_AGENT_ACTIONS),
            SettingsPage::Labels => i18n::t(i18n::MAC_SETTINGS_LABELS),
            SettingsPage::Templates => i18n::t(i18n::MAC_SETTINGS_TEMPLATES),
            SettingsPage::Workspace => i18n::t(i18n::MAC_SETTINGS_WORKSPACE),
            SettingsPage::Teams => i18n::t(i18n::MAC_SETTINGS_TEAMS),
            SettingsPage::Members => i18n::t(i18n::MAC_SETTINGS_MEMBERS),
            SettingsPage::Tokens => i18n::t(i18n::MAC_SETTINGS_API_TOKENS),
            SettingsPage::Connections => i18n::t(i18n::MAC_SETTINGS_CONNECTIONS),
            SettingsPage::Github => i18n::t(i18n::MAC_SETTINGS_GITHUB),
            SettingsPage::Webhooks => i18n::t(i18n::MAC_SETTINGS_WEBHOOKS),
            SettingsPage::ConnectedApps => i18n::t(i18n::MAC_SETTINGS_CONNECTED_APPS),
            SettingsPage::Subscription => i18n::t(i18n::MAC_SETTINGS_SUBSCRIPTION),
        }
    }
    /// Icon.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            SettingsPage::Preferences => "sliders-horizontal",
            SettingsPage::Profile => "circle-user-round",
            SettingsPage::Notifications => "bell",
            SettingsPage::Connect => "bot",
            SettingsPage::AgentActions => "zap",
            SettingsPage::Labels => "tag",
            SettingsPage::Templates => "file-text",
            SettingsPage::Workspace => "building-2",
            SettingsPage::Teams => "users",
            SettingsPage::Members => "user-plus",
            SettingsPage::Tokens => "code",
            SettingsPage::Connections => "link",
            SettingsPage::Github => "github",
            SettingsPage::Webhooks => "send",
            SettingsPage::ConnectedApps => "external-link",
            SettingsPage::Subscription => "sparkles",
        }
    }
}

/// Eid.
pub(crate) fn eid(s: &'static str, u: Uuid) -> gpui::ElementId {
    (s, u.as_u128() as usize).into()
}
