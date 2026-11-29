//! Which sidebar row stands for the page showing: exactly one row is lit on every route.
//!
//! Owns: `NavSpot`, `Tracklet::active_spot`. Pure decision over navigation state; every sidebar
//! row compares its own spot with it.
//! Not allowed: rendering, mutations.
use super::*;

/// One place in the sidebar that can be lit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NavSpot {
    Inbox,
    MyIssues,
    /// Workspace "Initiatives".
    Initiatives,
    /// Workspace "Projects".
    Projects,
    Members,
    /// Workspace "Views".
    Views,
    /// "More": the pages reached through its menu (cycles of every team).
    More,
    /// A starred issue, project, view or cycle.
    Favorite(Uuid),
    /// A saved view in the sidebar's Views section.
    SavedView(Uuid),
    /// A team's header, when its folder is closed.
    TeamFolder(Uuid),
    TeamIssues(Uuid),
    TeamCycles(Uuid),
    TeamProjects(Uuid),
    TeamViews(Uuid),
    TeamTriage(Uuid),
    Documents,
    TeamDocuments(Uuid),
    Drafts,
}

/// The folder key of a team in `NavState::collapsed`.
pub(super) fn team_key(team: Uuid) -> String {
    format!("team:{team}")
}

impl Tracklet {
    /// The row to light, `None` when the page has no row (search, settings, a hidden section).
    pub(crate) fn active_spot(&self) -> Option<NavSpot> {
        if let Some(d) = &self.detail
            && self.favorite_row_shown(FavKind::Issue, d.id)
        {
            return Some(NavSpot::Favorite(d.id));
        }
        match self.view {
            View::Inbox => Some(NavSpot::Inbox),
            View::MyIssues => Some(NavSpot::MyIssues),
            View::Search | View::Gallery | View::Archive(_) => None,
            View::Settings(p) => (p == SettingsPage::Members).then_some(NavSpot::Members),
            View::Initiatives | View::Initiative(_) => self.workspace_spot(NavSpot::Initiatives),
            View::Projects => self.workspace_spot(NavSpot::Projects),
            View::Cycles => self.workspace_spot(NavSpot::More),
            View::Views => self.workspace_spot(NavSpot::Views),
            View::Team(t) | View::Board(t) => self.team_spot(t, NavSpot::TeamIssues(t)),
            View::TeamProjects(t) => self.team_spot(t, NavSpot::TeamProjects(t)),
            View::TeamCycles(t) => self.team_spot(t, NavSpot::TeamCycles(t)),
            View::TeamViews(t) => self.team_spot(t, NavSpot::TeamViews(t)),
            View::Triage(t) => self.team_spot(t, NavSpot::TeamTriage(t)),
            View::Documents(Some(t)) => self.team_spot(t, NavSpot::TeamDocuments(t)),
            View::Documents(None) | View::Document(_) => self.workspace_spot(NavSpot::Documents),
            View::Drafts => Some(NavSpot::Drafts),
            View::Pulse | View::Dashboards | View::Dashboard(_) => {
                self.workspace_spot(NavSpot::More)
            }
            View::Project(p) => {
                if self.favorite_row_shown(FavKind::Project, p) {
                    return Some(NavSpot::Favorite(p));
                }
                if self.project_path(p).is_some() {
                    return self.workspace_spot(NavSpot::Initiatives);
                }
                match self.nav.projects_scope {
                    Some(t) => self.team_spot(t, NavSpot::TeamProjects(t)),
                    None => self.workspace_spot(NavSpot::Projects),
                }
            }
            View::Cycle(c) => {
                if self.favorite_row_shown(FavKind::Cycle, c) {
                    return Some(NavSpot::Favorite(c));
                }
                match self.lookup.cycles.iter().find(|x| x.id == c) {
                    Some(x) => self.team_spot(x.team, NavSpot::TeamCycles(x.team)),
                    None => self.workspace_spot(NavSpot::More),
                }
            }
            View::Saved(v) => {
                if self.favorite_row_shown(FavKind::View, v) {
                    return Some(NavSpot::Favorite(v));
                }
                if self.nav.is_open(SECTION_VIEWS) {
                    return Some(NavSpot::SavedView(v));
                }
                match self.view_team(v) {
                    Some(t) => self.team_spot(t, NavSpot::TeamViews(t)),
                    None => self.workspace_spot(NavSpot::Views),
                }
            }
        }
    }

    fn workspace_spot(&self, spot: NavSpot) -> Option<NavSpot> {
        self.nav.is_open(SECTION_WORKSPACE).then_some(spot)
    }

    fn team_spot(&self, team: Uuid, row: NavSpot) -> Option<NavSpot> {
        if !self.nav.is_open(SECTION_TEAMS) {
            return None;
        }
        Some(if self.nav.is_open(&team_key(team)) {
            row
        } else {
            NavSpot::TeamFolder(team)
        })
    }

    /// Whether the Favorites section is showing a row for this entity.
    fn favorite_row_shown(&self, kind: FavKind, id: Uuid) -> bool {
        if !self.nav.is_open(SECTION_FAVORITES) {
            return false;
        }
        let favs = &self.nav.favorites;
        if favs.touched || !favs.items.is_empty() {
            return favs.contains(kind, id);
        }
        kind == FavKind::Project && self.default_favorite_projects().contains(&id)
    }
}
