//! Window/pane title of the current view.
//!
//! Owns: `Tracklet::view_title`, `view_title_pub`, `breadcrumbs` (`Crumb`, `CrumbGo`).
//! Entry points: `view_title`, `breadcrumbs`.
//! Depends on: `data::View`.
use super::*;
use crate::i18n;

/// Where clicking a breadcrumb segment goes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CrumbGo {
    /// The current page: not clickable.
    Here,
    /// Another view.
    View(View),
    /// Close the open issue and show the view behind it.
    CloseDetail,
    /// Open the dropdown that switches to a sibling of the current page.
    Switch(GoKind),
    /// Leave a team's settings page for the list of teams.
    TeamsList,
}

/// One breadcrumb segment (`Engineering > Issues > ENG-12`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Crumb {
    pub label: String,
    pub go: CrumbGo,
}

fn settings_page_name(p: SettingsPage) -> &'static str {
    match p {
        SettingsPage::Preferences => i18n::t(i18n::MAC_LISTS_PREFERENCES),
        SettingsPage::Profile => i18n::t(i18n::MAC_LISTS_PROFILE),
        SettingsPage::Notifications => i18n::t(i18n::MAC_LISTS_NOTIFICATIONS),
        SettingsPage::Labels => i18n::t(i18n::MAC_LISTS_LABELS),
        SettingsPage::Templates => i18n::t(i18n::MAC_LISTS_TEMPLATES),
        SettingsPage::Workspace => i18n::t(i18n::MAC_LISTS_WORKSPACE),
        SettingsPage::Teams => i18n::t(i18n::MAC_LISTS_TEAMS),
        SettingsPage::Members => i18n::t(i18n::MAC_LISTS_MEMBERS),
        SettingsPage::Tokens => i18n::t(i18n::MAC_LISTS_API_TOKENS),
        SettingsPage::Connect => i18n::t(i18n::MAC_LISTS_CONNECT_AGENTS),
        SettingsPage::AgentActions => i18n::t(i18n::MAC_LISTS_AGENT_ACTIONS),
        SettingsPage::Connections => i18n::t(i18n::MAC_LISTS_CONNECTIONS),
        SettingsPage::Github => i18n::t(i18n::MAC_LISTS_GITHUB),
        SettingsPage::Webhooks => i18n::t(i18n::MAC_LISTS_WEBHOOKS),
        SettingsPage::ConnectedApps => i18n::t(i18n::MAC_LISTS_CONNECTED_APPS),
        SettingsPage::Subscription => i18n::t(i18n::MAC_SETTINGS_SUBSCRIPTION),
    }
}

fn team_name(l: &Lookup, t: Uuid) -> &str {
    l.team(t)
        .map_or(i18n::t(i18n::MAC_LISTS_TEAM), |t| t.name.as_str())
}

impl Tracklet {
    /// View title pub.
    pub fn view_title_pub(&self) -> String {
        self.view_title()
    }

    /// View title.
    pub(crate) fn view_title(&self) -> String {
        let l = &self.lookup;
        match &self.view {
            View::MyIssues => i18n::t(i18n::MAC_LISTS_MY_ISSUES).into(),
            View::Inbox => i18n::t(i18n::MAC_LISTS_INBOX).into(),
            View::Team(t) => format!("{} · {}", team_name(l, *t), i18n::t(i18n::MAC_LISTS_ISSUES)),
            View::Board(t) => format!("{} · {}", team_name(l, *t), i18n::t(i18n::MAC_LISTS_BOARD)),
            View::Projects => i18n::t(i18n::MAC_LISTS_PROJECTS).into(),
            View::Initiatives => i18n::t(i18n::MAC_LISTS_INITIATIVES).into(),
            View::Initiative(id) => format!(
                "{} · {}",
                i18n::t(i18n::MAC_LISTS_INITIATIVE),
                self.initiative(*id).map(|i| i.name).unwrap_or_default()
            ),
            View::Cycles => i18n::t(i18n::MAC_LISTS_CYCLES).into(),
            View::Views => i18n::t(i18n::MAC_LISTS_VIEWS).into(),
            View::TeamProjects(t) => format!(
                "{} · {}",
                team_name(l, *t),
                i18n::t(i18n::MAC_LISTS_PROJECTS)
            ),
            View::TeamCycles(t) => {
                format!("{} · {}", team_name(l, *t), i18n::t(i18n::MAC_LISTS_CYCLES))
            }
            View::TeamViews(t) => {
                format!("{} · {}", team_name(l, *t), i18n::t(i18n::MAC_LISTS_VIEWS))
            }
            View::Gallery => i18n::t(i18n::MAC_LISTS_COMPONENTS).into(),
            View::Settings(_) => i18n::t(i18n::MAC_LISTS_SETTINGS).into(),
            View::Search => i18n::t(i18n::MAC_LISTS_SEARCH2).into(),
            View::Archive(t) => format!(
                "{} · {}",
                team_name(l, *t),
                i18n::t(i18n::MAC_LISTS_ARCHIVES_TITLE)
            ),
            View::Drafts => i18n::t(i18n::MAC_LISTS_DRAFTS).into(),
            View::Agent(chat) => self
                .agent_chat_title(*chat)
                .unwrap_or_else(|| i18n::t(i18n::MAC_LISTS_AGENT).into()),
            View::Pulse => i18n::t(i18n::MAC_LISTS_PULSE).into(),
            View::Dashboards => i18n::t(i18n::MAC_LISTS_DASHBOARDS_TITLE).into(),
            View::Dashboard(d) => self.dashboard_name(*d),
            View::Documents(None) => i18n::t(i18n::MAC_LISTS_DOCUMENTS).into(),
            View::Documents(Some(t)) => format!(
                "{} · {}",
                team_name(l, *t),
                i18n::t(i18n::MAC_LISTS_DOCUMENTS)
            ),
            View::Document(d) => self.document_name(*d),
            View::Triage(t) => {
                format!("{} · {}", team_name(l, *t), i18n::t(i18n::MAC_LISTS_TRIAGE))
            }
            View::Project(p) => format!(
                "{} · {}",
                i18n::t(i18n::MAC_LISTS_PROJECT),
                l.projects
                    .iter()
                    .find(|x| x.id == *p)
                    .map_or("", |x| x.name.as_str())
            ),
            View::Cycle(c) => format!(
                "{} · {}",
                i18n::t(i18n::MAC_LISTS_CYCLE),
                l.cycles
                    .iter()
                    .find(|x| x.id == *c)
                    .map_or("", |x| x.name.as_str())
            ),
            View::Saved(v) => format!(
                "{} · {}",
                i18n::t(i18n::MAC_LISTS_VIEW),
                l.views
                    .iter()
                    .find(|x| x.0 == *v)
                    .map_or("", |x| x.1.as_str())
            ),
        }
    }

    /// Breadcrumb path of the current page (team > view, project > tab, settings > page), plus the
    /// open issue. Every segment but the last links somewhere.
    pub(crate) fn breadcrumbs(&self) -> Vec<Crumb> {
        let l = &self.lookup;
        let c = |label: &str, go: CrumbGo| Crumb {
            label: label.to_string(),
            go,
        };
        let team = |t: Uuid| team_name(l, t).to_string();
        // The team segment in front of every team page.
        let of_team = |t: Uuid| c(&team(t), CrumbGo::View(self.team_issues_view(t)));
        let mut v = match &self.view {
            View::MyIssues => vec![c(i18n::t(i18n::MAC_LISTS_MY_ISSUES), CrumbGo::Here)],
            View::Inbox => vec![c(i18n::t(i18n::MAC_LISTS_INBOX), CrumbGo::Here)],
            View::Search => vec![c(i18n::t(i18n::MAC_LISTS_SEARCH2), CrumbGo::Here)],
            View::Gallery => vec![c(i18n::t(i18n::MAC_LISTS_COMPONENTS), CrumbGo::Here)],
            View::Projects => vec![c(i18n::t(i18n::MAC_LISTS_PROJECTS), CrumbGo::Here)],
            View::Initiatives => vec![c(i18n::t(i18n::MAC_LISTS_INITIATIVES), CrumbGo::Here)],
            View::Initiative(id) => {
                let name = self.initiative(*id).map_or_else(
                    || i18n::t(i18n::MAC_LISTS_INITIATIVE).to_string(),
                    |i| i.name,
                );
                vec![
                    c(
                        i18n::t(i18n::MAC_LISTS_INITIATIVES),
                        CrumbGo::View(View::Initiatives),
                    ),
                    c(&name, CrumbGo::Switch(GoKind::Initiative)),
                ]
            }
            View::Cycles => vec![c(i18n::t(i18n::MAC_LISTS_CYCLES), CrumbGo::Here)],
            View::Views => vec![c(i18n::t(i18n::MAC_LISTS_VIEWS), CrumbGo::Here)],
            View::Team(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_ISSUES), CrumbGo::Here),
            ],
            View::Board(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_BOARD), CrumbGo::Here),
            ],
            View::TeamProjects(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_PROJECTS), CrumbGo::Here),
            ],
            View::TeamCycles(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_CYCLES), CrumbGo::Here),
            ],
            View::TeamViews(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_VIEWS), CrumbGo::Here),
            ],
            View::Archive(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_ARCHIVES_TITLE), CrumbGo::Here),
            ],
            View::Drafts => vec![c(i18n::t(i18n::MAC_LISTS_DRAFTS), CrumbGo::Here)],
            View::Agent(chat) => match self.agent_chat_title(*chat) {
                Some(title) => vec![
                    c(
                        i18n::t(i18n::MAC_LISTS_AGENT),
                        CrumbGo::View(View::Agent(None)),
                    ),
                    c(&title, CrumbGo::Here),
                ],
                None => vec![c(i18n::t(i18n::MAC_LISTS_AGENT), CrumbGo::Here)],
            },
            View::Pulse => vec![c(i18n::t(i18n::MAC_LISTS_PULSE), CrumbGo::Here)],
            View::Dashboards => vec![c(i18n::t(i18n::MAC_LISTS_DASHBOARDS_TITLE), CrumbGo::Here)],
            View::Dashboard(d) => vec![
                c(
                    i18n::t(i18n::MAC_LISTS_DASHBOARDS_TITLE),
                    CrumbGo::View(View::Dashboards),
                ),
                c(&self.dashboard_name(*d), CrumbGo::Here),
            ],
            View::Documents(None) => vec![c(i18n::t(i18n::MAC_LISTS_DOCUMENTS), CrumbGo::Here)],
            View::Documents(Some(t)) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_DOCUMENTS), CrumbGo::Here),
            ],
            View::Document(d) => vec![
                c(
                    i18n::t(i18n::MAC_LISTS_DOCUMENTS),
                    CrumbGo::View(View::Documents(None)),
                ),
                c(&self.document_name(*d), CrumbGo::Here),
            ],
            View::Triage(t) => vec![
                of_team(*t),
                c(i18n::t(i18n::MAC_LISTS_TRIAGE), CrumbGo::Here),
            ],
            View::Project(p) => {
                // Browsed from a team's projects: the path goes back there.
                let from = self.project_path(*p).and_then(|i| self.initiative(i));
                let mut v = match (from, self.nav.projects_scope) {
                    // Browsed from an initiative: the path goes back to it.
                    (Some(i), _) => vec![
                        c(
                            i18n::t(i18n::MAC_LISTS_INITIATIVES),
                            CrumbGo::View(View::Initiatives),
                        ),
                        c(&i.name, CrumbGo::View(View::Initiative(i.id))),
                    ],
                    (None, Some(t)) => vec![
                        of_team(t),
                        c(
                            i18n::t(i18n::MAC_LISTS_PROJECTS),
                            CrumbGo::View(View::TeamProjects(t)),
                        ),
                    ],
                    (None, None) => vec![c(
                        i18n::t(i18n::MAC_LISTS_PROJECTS),
                        CrumbGo::View(View::Projects),
                    )],
                };
                let name = l
                    .projects
                    .iter()
                    .find(|x| x.id == *p)
                    .map_or(i18n::t(i18n::MAC_LISTS_PROJECT), |x| x.name.as_str());
                v.push(c(name, CrumbGo::Switch(GoKind::Project)));
                v
            }
            View::Cycle(id) => {
                let cycle = l.cycles.iter().find(|x| x.id == *id);
                let mut v = match cycle {
                    Some(x) => vec![
                        of_team(x.team),
                        c(
                            i18n::t(i18n::MAC_LISTS_CYCLES),
                            CrumbGo::View(View::TeamCycles(x.team)),
                        ),
                    ],
                    None => vec![c(
                        i18n::t(i18n::MAC_LISTS_CYCLES),
                        CrumbGo::View(View::Cycles),
                    )],
                };
                let name = cycle.map_or(i18n::t(i18n::MAC_LISTS_CYCLE), |x| x.name.as_str());
                v.push(c(name, CrumbGo::Switch(GoKind::Cycle)));
                v
            }
            View::Saved(id) => {
                // A team's view starts at that team.
                let owner = self.view_team(*id).filter(|t| l.team(*t).is_some());
                let mut v = match owner {
                    Some(t) => vec![
                        of_team(t),
                        c(
                            i18n::t(i18n::MAC_LISTS_VIEWS),
                            CrumbGo::View(View::TeamViews(t)),
                        ),
                    ],
                    None => vec![c(
                        i18n::t(i18n::MAC_LISTS_VIEWS),
                        CrumbGo::View(View::Views),
                    )],
                };
                let name = l
                    .views
                    .iter()
                    .find(|x| x.0 == *id)
                    .map_or(i18n::t(i18n::MAC_LISTS_VIEW), |x| x.1.as_str());
                v.push(c(name, CrumbGo::Switch(GoKind::View)));
                v
            }
            View::Settings(p) => {
                let mut v = vec![
                    c(
                        i18n::t(i18n::MAC_LISTS_SETTINGS),
                        CrumbGo::View(View::Settings(SettingsPage::Preferences)),
                    ),
                    c(settings_page_name(*p), CrumbGo::Here),
                ];
                let open_team = self.settings.team_sel.and_then(|t| l.team(t));
                if *p == SettingsPage::Teams
                    && let Some(t) = open_team
                {
                    v[1].go = CrumbGo::TeamsList;
                    v.push(c(&t.name, CrumbGo::Here));
                }
                v
            }
        };
        if let Some(d) = &self.detail {
            if let Some(last) = v.last_mut() {
                last.go = CrumbGo::CloseDetail;
            }
            // The issue's project stands between, unless the path already goes through it.
            let project = self
                .sync
                .read(|c| {
                    c.pool
                        .get(ModelKind::Issue, d.id)
                        .and_then(|r| r.id_field("project_id"))
                })
                .and_then(|p| l.projects.iter().find(|x| x.id == p));
            if let Some(p) = project
                && self.view != View::Project(p.id)
            {
                v.push(c(&p.name, CrumbGo::View(View::Project(p.id))));
            }
            v.push(c(&self.identifier_of(d.id), CrumbGo::Here));
        }
        v
    }
}
