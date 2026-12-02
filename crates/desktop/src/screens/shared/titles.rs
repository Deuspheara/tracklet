//! Window/pane title of the current view.
//!
//! Owns: `Tracklet::view_title`, `view_title_pub`, `breadcrumbs` (`Crumb`, `CrumbGo`).
//! Entry points: `view_title`, `breadcrumbs`.
//! Depends on: `data::View`.
use super::*;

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
        SettingsPage::Preferences => "Preferences",
        SettingsPage::Profile => "Profile",
        SettingsPage::Notifications => "Notifications",
        SettingsPage::Labels => "Labels",
        SettingsPage::Templates => "Templates",
        SettingsPage::Workspace => "Workspace",
        SettingsPage::Teams => "Teams",
        SettingsPage::Members => "Members",
        SettingsPage::Tokens => "API tokens",
        SettingsPage::Connect => "Connect agents",
        SettingsPage::AgentActions => "Agent actions",
        SettingsPage::Connections => "Connections",
        SettingsPage::Github => "GitHub",
        SettingsPage::Webhooks => "Webhooks",
        SettingsPage::ConnectedApps => "Connected apps",
    }
}

fn team_name(l: &Lookup, t: Uuid) -> &str {
    l.team(t).map_or("Team", |t| t.name.as_str())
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
            View::MyIssues => "My issues".into(),
            View::Inbox => "Inbox".into(),
            View::Team(t) => format!("{} · Issues", team_name(l, *t)),
            View::Board(t) => format!("{} · Board", team_name(l, *t)),
            View::Projects => "Projects".into(),
            View::Initiatives => "Initiatives".into(),
            View::Initiative(id) => format!(
                "Initiative · {}",
                self.initiative(*id).map(|i| i.name).unwrap_or_default()
            ),
            View::Cycles => "Cycles".into(),
            View::Views => "Views".into(),
            View::TeamProjects(t) => format!("{} · Projects", team_name(l, *t)),
            View::TeamCycles(t) => format!("{} · Cycles", team_name(l, *t)),
            View::TeamViews(t) => format!("{} · Views", team_name(l, *t)),
            View::Gallery => "Components".into(),
            View::Settings(_) => "Settings".into(),
            View::Search => "Search".into(),
            View::Archive(t) => format!("{} · Archive", team_name(l, *t)),
            View::Drafts => "Drafts".into(),
            View::Agent(chat) => self
                .agent_chat_title(*chat)
                .unwrap_or_else(|| "Agent".into()),
            View::Pulse => "Pulse".into(),
            View::Dashboards => "Dashboards".into(),
            View::Dashboard(d) => self.dashboard_name(*d),
            View::Documents(None) => "Documents".into(),
            View::Documents(Some(t)) => format!("{} · Documents", team_name(l, *t)),
            View::Document(d) => self.document_name(*d),
            View::Triage(t) => format!("{} · Triage", team_name(l, *t)),
            View::Project(p) => format!(
                "Project · {}",
                l.projects
                    .iter()
                    .find(|x| x.id == *p)
                    .map_or("", |x| x.name.as_str())
            ),
            View::Cycle(c) => format!(
                "Cycle · {}",
                l.cycles
                    .iter()
                    .find(|x| x.id == *c)
                    .map_or("", |x| x.name.as_str())
            ),
            View::Saved(v) => format!(
                "View · {}",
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
            View::MyIssues => vec![c("My issues", CrumbGo::Here)],
            View::Inbox => vec![c("Inbox", CrumbGo::Here)],
            View::Search => vec![c("Search", CrumbGo::Here)],
            View::Gallery => vec![c("Components", CrumbGo::Here)],
            View::Projects => vec![c("Projects", CrumbGo::Here)],
            View::Initiatives => vec![c("Initiatives", CrumbGo::Here)],
            View::Initiative(id) => {
                let name = self
                    .initiative(*id)
                    .map_or_else(|| "Initiative".to_string(), |i| i.name);
                vec![
                    c("Initiatives", CrumbGo::View(View::Initiatives)),
                    c(&name, CrumbGo::Switch(GoKind::Initiative)),
                ]
            }
            View::Cycles => vec![c("Cycles", CrumbGo::Here)],
            View::Views => vec![c("Views", CrumbGo::Here)],
            View::Team(t) => vec![of_team(*t), c("Issues", CrumbGo::Here)],
            View::Board(t) => vec![of_team(*t), c("Board", CrumbGo::Here)],
            View::TeamProjects(t) => vec![of_team(*t), c("Projects", CrumbGo::Here)],
            View::TeamCycles(t) => vec![of_team(*t), c("Cycles", CrumbGo::Here)],
            View::TeamViews(t) => vec![of_team(*t), c("Views", CrumbGo::Here)],
            View::Archive(t) => vec![of_team(*t), c("Archive", CrumbGo::Here)],
            View::Drafts => vec![c("Drafts", CrumbGo::Here)],
            View::Agent(chat) => match self.agent_chat_title(*chat) {
                Some(title) => vec![
                    c("Agent", CrumbGo::View(View::Agent(None))),
                    c(&title, CrumbGo::Here),
                ],
                None => vec![c("Agent", CrumbGo::Here)],
            },
            View::Pulse => vec![c("Pulse", CrumbGo::Here)],
            View::Dashboards => vec![c("Dashboards", CrumbGo::Here)],
            View::Dashboard(d) => vec![
                c("Dashboards", CrumbGo::View(View::Dashboards)),
                c(&self.dashboard_name(*d), CrumbGo::Here),
            ],
            View::Documents(None) => vec![c("Documents", CrumbGo::Here)],
            View::Documents(Some(t)) => vec![of_team(*t), c("Documents", CrumbGo::Here)],
            View::Document(d) => vec![
                c("Documents", CrumbGo::View(View::Documents(None))),
                c(&self.document_name(*d), CrumbGo::Here),
            ],
            View::Triage(t) => vec![of_team(*t), c("Triage", CrumbGo::Here)],
            View::Project(p) => {
                // Browsed from a team's projects: the path goes back there.
                let from = self.project_path(*p).and_then(|i| self.initiative(i));
                let mut v = match (from, self.nav.projects_scope) {
                    // Browsed from an initiative: the path goes back to it.
                    (Some(i), _) => vec![
                        c("Initiatives", CrumbGo::View(View::Initiatives)),
                        c(&i.name, CrumbGo::View(View::Initiative(i.id))),
                    ],
                    (None, Some(t)) => vec![
                        of_team(t),
                        c("Projects", CrumbGo::View(View::TeamProjects(t))),
                    ],
                    (None, None) => vec![c("Projects", CrumbGo::View(View::Projects))],
                };
                let name = l
                    .projects
                    .iter()
                    .find(|x| x.id == *p)
                    .map_or("Project", |x| x.name.as_str());
                v.push(c(name, CrumbGo::Switch(GoKind::Project)));
                v
            }
            View::Cycle(id) => {
                let cycle = l.cycles.iter().find(|x| x.id == *id);
                let mut v = match cycle {
                    Some(x) => vec![
                        of_team(x.team),
                        c("Cycles", CrumbGo::View(View::TeamCycles(x.team))),
                    ],
                    None => vec![c("Cycles", CrumbGo::View(View::Cycles))],
                };
                let name = cycle.map_or("Cycle", |x| x.name.as_str());
                v.push(c(name, CrumbGo::Switch(GoKind::Cycle)));
                v
            }
            View::Saved(id) => {
                // A team's view starts at that team.
                let owner = self.view_team(*id).filter(|t| l.team(*t).is_some());
                let mut v = match owner {
                    Some(t) => vec![of_team(t), c("Views", CrumbGo::View(View::TeamViews(t)))],
                    None => vec![c("Views", CrumbGo::View(View::Views))],
                };
                let name = l
                    .views
                    .iter()
                    .find(|x| x.0 == *id)
                    .map_or("View", |x| x.1.as_str());
                v.push(c(name, CrumbGo::Switch(GoKind::View)));
                v
            }
            View::Settings(p) => {
                let mut v = vec![
                    c(
                        "Settings",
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
