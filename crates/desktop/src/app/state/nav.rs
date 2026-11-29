//! Navigation state: back/forward history, per-route memory, sidebar layout, workspace switcher.
//!
//! Owns: `Route`, `History` (push/back/forward/truncate), route keys, `NavState`, `WorkspaceInfo`.
//! Entry points: `History::push`, `route_key`, `parse_route_key`, `NavState::new`.
//! Depends on: `data::View`, `services::window_state`. Not allowed: gpui entities, rendering.
use super::favorites::FavoritesState;
use crate::data::{SettingsPage, View};
use crate::services::window_state::{
    RAIL_DEFAULT, RAIL_MAX, RAIL_MIN, RouteMemory, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN,
    WinBounds, WindowState,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;
use web_time::Instant;

/// One place in the history: a view, optionally with an issue open on top of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Route {
    pub view: View,
    pub detail: Option<Uuid>,
}

/// Back/forward stack. `entries[pos]` is the current route.
#[derive(Clone, Debug)]
pub struct History {
    entries: Vec<Route>,
    pos: usize,
}

/// Most routes kept; the oldest are dropped first.
const HISTORY_CAP: usize = 100;

impl History {
    /// History whose only entry is `start`.
    pub fn new(start: Route) -> Self {
        History {
            entries: vec![start],
            pos: 0,
        }
    }
    /// The current route.
    pub fn current(&self) -> &Route {
        &self.entries[self.pos]
    }
    /// Visit `r`: forward entries are dropped. Returns false (and changes nothing) when `r` is already current.
    pub fn push(&mut self, r: Route) -> bool {
        if *self.current() == r {
            return false;
        }
        self.entries.truncate(self.pos + 1);
        self.entries.push(r);
        if self.entries.len() > HISTORY_CAP {
            self.entries.remove(0);
        }
        self.pos = self.entries.len() - 1;
        true
    }
    /// The most recent route up to the current one whose view satisfies `pred`.
    pub fn last_view_where(&self, pred: impl Fn(&View) -> bool) -> Option<View> {
        self.entries[..=self.pos]
            .iter()
            .rev()
            .map(|r| &r.view)
            .find(|v| pred(v))
            .cloned()
    }
    /// Whether there is an older route.
    pub fn can_back(&self) -> bool {
        self.pos > 0
    }
    /// Whether there is a newer route (after going back).
    pub fn can_forward(&self) -> bool {
        self.pos + 1 < self.entries.len()
    }
    /// Step back; the new current route, if any.
    pub fn back(&mut self) -> Option<Route> {
        self.can_back().then(|| {
            self.pos -= 1;
            self.current().clone()
        })
    }
    /// Step forward; the new current route, if any.
    pub fn forward(&mut self) -> Option<Route> {
        self.can_forward().then(|| {
            self.pos += 1;
            self.current().clone()
        })
    }
    /// Number of routes kept.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Stable string for a view (memory map key, persisted last route).
pub fn route_key(v: &View) -> String {
    match v {
        View::MyIssues => "my".into(),
        View::Inbox => "inbox".into(),
        View::Team(t) => format!("team:{t}"),
        View::Board(t) => format!("board:{t}"),
        View::Projects => "projects".into(),
        View::Cycles => "cycles".into(),
        View::Views => "views".into(),
        View::TeamProjects(t) => format!("team-projects:{t}"),
        View::TeamCycles(t) => format!("team-cycles:{t}"),
        View::TeamViews(t) => format!("team-views:{t}"),
        View::Project(p) => format!("project:{p}"),
        View::Initiatives => "initiatives".into(),
        View::Initiative(i) => format!("initiative:{i}"),
        View::Cycle(c) => format!("cycle:{c}"),
        View::Saved(s) => format!("saved:{s}"),
        View::Gallery => "gallery".into(),
        View::Settings(p) => format!("settings:{}", settings_key(*p)),
        View::Search => "search".into(),
        View::Archive(t) => format!("archive:{t}"),
        View::Triage(t) => format!("triage:{t}"),
        View::Documents(None) => "documents".into(),
        View::Documents(Some(t)) => format!("documents:{t}"),
        View::Document(d) => format!("document:{d}"),
        View::Drafts => "drafts".into(),
        View::Pulse => "pulse".into(),
        View::Dashboards => "dashboards".into(),
        View::Dashboard(d) => format!("dashboard:{d}"),
    }
}

fn settings_key(p: SettingsPage) -> &'static str {
    match p {
        SettingsPage::Preferences => "preferences",
        SettingsPage::Profile => "profile",
        SettingsPage::Notifications => "notifications",
        SettingsPage::Connect => "connect",
        SettingsPage::AgentActions => "agents",
        SettingsPage::Labels => "labels",
        SettingsPage::Templates => "templates",
        SettingsPage::Workspace => "workspace",
        SettingsPage::Teams => "teams",
        SettingsPage::Members => "members",
        SettingsPage::Tokens => "tokens",
        SettingsPage::Github => "github",
        SettingsPage::Webhooks => "webhooks",
    }
}

/// Inverse of [`route_key`]; `None` for unknown keys.
pub fn parse_route_key(k: &str) -> Option<View> {
    let id = |s: &str| Uuid::parse_str(s).ok();
    let (head, tail) = k.split_once(':').unwrap_or((k, ""));
    Some(match head {
        "my" => View::MyIssues,
        "inbox" => View::Inbox,
        "projects" => View::Projects,
        "cycles" => View::Cycles,
        "views" => View::Views,
        "team-projects" => View::TeamProjects(id(tail)?),
        "team-cycles" => View::TeamCycles(id(tail)?),
        "team-views" => View::TeamViews(id(tail)?),
        "gallery" => View::Gallery,
        "search" => View::Search,
        "archive" => View::Archive(id(tail)?),
        "triage" => View::Triage(id(tail)?),
        "documents" if tail.is_empty() => View::Documents(None),
        "documents" => View::Documents(Some(id(tail)?)),
        "document" => View::Document(id(tail)?),
        "drafts" => View::Drafts,
        "pulse" => View::Pulse,
        "dashboards" => View::Dashboards,
        "dashboard" => View::Dashboard(id(tail)?),
        "team" => View::Team(id(tail)?),
        "board" => View::Board(id(tail)?),
        "project" => View::Project(id(tail)?),
        "initiatives" => View::Initiatives,
        "initiative" => View::Initiative(id(tail)?),
        "cycle" => View::Cycle(id(tail)?),
        "saved" => View::Saved(id(tail)?),
        "settings" => View::Settings(match tail {
            "preferences" => SettingsPage::Preferences,
            "profile" => SettingsPage::Profile,
            "notifications" => SettingsPage::Notifications,
            "connect" => SettingsPage::Connect,
            "agents" => SettingsPage::AgentActions,
            "labels" => SettingsPage::Labels,
            "templates" => SettingsPage::Templates,
            "workspace" => SettingsPage::Workspace,
            "teams" => SettingsPage::Teams,
            "members" => SettingsPage::Members,
            "tokens" => SettingsPage::Tokens,
            "github" => SettingsPage::Github,
            "webhooks" => SettingsPage::Webhooks,
            _ => return None,
        }),
        _ => return None,
    })
}

/// A workspace of the signed-in account (from `GET /me`).
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceInfo {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
}

/// Requests the app makes to the window root (which owns the session): see `root/`.
#[derive(Clone, Debug)]
pub enum AppEvent {
    /// Reconnect to another workspace of the account.
    SwitchWorkspace(Uuid),
    /// Open the onboarding workspace step.
    NewWorkspace,
    /// End this session and return to sign-in.
    SignOut,
}

/// Bounds key of the breadcrumb the "go to" dropdown hangs under.
pub const SWITCH_CRUMB: &str = "crumb-switch";

/// Sidebar section ids stored in `NavState::collapsed`.
pub const SECTION_WORKSPACE: &str = "workspace";
pub const SECTION_FAVORITES: &str = "favorites";
pub const SECTION_TEAMS: &str = "teams";
pub const SECTION_VIEWS: &str = "views";

/// What a sidebar / list context menu acts on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityTarget {
    View(Uuid),
    Project(Uuid),
}

/// An open entity context menu at window position (`x`, `y`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EntityMenu {
    pub target: EntityTarget,
    pub x: f32,
    pub y: f32,
}

/// Below this window width the sidebar collapses on its own.
pub const AUTO_COLLAPSE_W: f32 = 1000.;
/// Below this window width properties rails stack under the content.
pub const RAIL_STACK_W: f32 = 1100.;
/// Below this window width (a phone: the desktop window cannot be this narrow) the issue's
/// properties go under it and the sidebar closes once a page is chosen.
pub const PHONE_W: f32 = 640.;
/// A phone window shorter than this (its keyboard is open) has no room for the properties.
const PHONE_SHORT_H: f32 = 560.;

/// All navigation / shell state of the window.
pub struct NavState {
    /// The history of the tab showing.
    pub history: History,
    pub tabs: super::Tabs,
    /// What a link or notification asked to open, and the invitation awaiting confirmation.
    pub links: super::LinkState,
    /// Memory of every visited route (filters, cursor, scroll), persisted.
    pub memory: BTreeMap<String, RouteMemory>,
    pub sidebar_w: f32,
    pub sidebar_collapsed: bool,
    /// Window width in logical px, refreshed every frame (responsive layouts read it).
    pub win_w: f32,
    /// Window height in logical px, refreshed every frame.
    pub win_h: f32,
    /// The sidebar was collapsed by the narrow-window rule, not by the user (not persisted).
    pub auto_collapsed: bool,
    /// Last width class seen by `fit_sidebar` (rule only acts on transitions).
    narrow_seen: bool,
    /// Running sidebar width tween: (start, from px, to px).
    pub sidebar_anim: Option<(Instant, f32, f32)>,
    /// The sidebar resize handle is being dragged.
    pub resizing: bool,
    /// Width of the detail pages' properties rail.
    pub rail_w: f32,
    /// Its handle is being dragged: where the pointer and the width started.
    pub rail_drag: Option<(f32, f32)>,
    /// Collapsed sections (`SECTION_*`) and team folders (`team:<id>`).
    pub collapsed: BTreeSet<String>,
    pub favorites: FavoritesState,
    pub workspaces: Vec<WorkspaceInfo>,
    pub ws_menu: bool,
    /// The "More" menu of the sidebar is open.
    pub more_menu: bool,
    /// Teams whose issues were last shown as a board (persisted).
    pub board_teams: BTreeSet<Uuid>,
    /// The other pages last shown as a board, by `page_layout_key` (persisted).
    pub board_pages: BTreeSet<String>,
    /// The team whose project list led to the project page showing (sidebar highlight and
    /// previous / next project).
    pub projects_scope: Option<Uuid>,
    /// The initiative each project page was opened from: its breadcrumbs, sidebar highlight and
    /// previous / next project stay in it (history steps included).
    pub initiative_paths: BTreeMap<Uuid, Uuid>,
    /// A page to show at the next frame, asked for where no `Window` is at hand.
    pub pending_view: Option<View>,
    /// When the switcher last closed (an outside click on its own trigger must not reopen it).
    pub ws_menu_closed: Option<Instant>,
    /// Context menu of a saved view / project (sidebar row, list row).
    pub entity_menu: Option<EntityMenu>,
    /// Write `window.json` (only the real app; tests and captures leave this off).
    pub persist: bool,
    pub dirty: bool,
    pub bounds: Option<WinBounds>,
    /// Scroll to restore once the list has enough rows (cold start).
    pub pending_scroll: Option<(usize, f32)>,
    /// Display options JSON restored from disk, applied once.
    pub display_json: String,
}

impl NavState {
    /// Fresh state starting at `start`.
    pub fn new(start: Route) -> Self {
        NavState {
            history: History::new(start),
            tabs: Default::default(),
            links: Default::default(),
            memory: BTreeMap::new(),
            sidebar_w: SIDEBAR_DEFAULT,
            sidebar_collapsed: false,
            win_w: 1440.,
            win_h: 900.,
            auto_collapsed: false,
            narrow_seen: false,
            sidebar_anim: None,
            resizing: false,
            rail_w: RAIL_DEFAULT,
            rail_drag: None,
            collapsed: BTreeSet::new(),
            favorites: FavoritesState::default(),
            workspaces: vec![],
            ws_menu: false,
            more_menu: false,
            board_teams: BTreeSet::new(),
            board_pages: BTreeSet::new(),
            projects_scope: None,
            initiative_paths: BTreeMap::new(),
            pending_view: None,
            ws_menu_closed: None,
            entity_menu: None,
            persist: false,
            dirty: false,
            bounds: None,
            pending_scroll: None,
            display_json: String::new(),
        }
    }

    /// Set the rail width (clamped to its limits).
    pub fn set_rail_w(&mut self, w: f32) {
        self.rail_w = w.clamp(RAIL_MIN, RAIL_MAX);
        self.dirty = true;
    }

    /// Set the sidebar width (clamped to 200..360).
    pub fn set_sidebar_w(&mut self, w: f32) {
        self.sidebar_w = w.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        self.dirty = true;
    }

    /// Whether a section or folder is open.
    pub fn is_open(&self, key: &str) -> bool {
        !self.collapsed.contains(key)
    }

    /// Open or close a section; true when it is now open.
    pub fn toggle_section(&mut self, key: &str) -> bool {
        self.dirty = true;
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_string());
            false
        } else {
            true
        }
    }

    /// Sidebar width right now (0 when collapsed), following the running tween.
    pub fn sidebar_width_now(&self) -> f32 {
        match self.sidebar_anim {
            Some((since, from, to)) => {
                let p = ui::motion::progress(since, ui::motion::SLOW);
                from + (to - from) * p
            }
            None if self.sidebar_collapsed => 0.,
            None => self.sidebar_w,
        }
    }

    /// Whether the width tween is still running (and drop it once done).
    pub fn animating(&mut self) -> bool {
        match self.sidebar_anim {
            Some((since, _, _)) if since.elapsed() >= ui::motion::SLOW => {
                self.sidebar_anim = None;
                false
            }
            Some(_) if ui::motion::reduce_motion() => {
                self.sidebar_anim = None;
                false
            }
            Some(_) => true,
            None => false,
        }
    }

    /// Record the window width and apply the narrow-window rule: crossing below
    /// `AUTO_COLLAPSE_W` collapses the sidebar (instantly), crossing back up restores it, unless
    /// the user toggled it in between. Manual toggles while narrow are never fought.
    pub fn fit_sidebar(&mut self, win_w: f32) {
        self.win_w = win_w;
        let narrow = win_w < AUTO_COLLAPSE_W;
        if narrow == self.narrow_seen {
            return;
        }
        self.narrow_seen = narrow;
        if narrow && !self.sidebar_collapsed {
            self.sidebar_collapsed = true;
            self.auto_collapsed = true;
            self.sidebar_anim = None;
        } else if !narrow && self.auto_collapsed {
            self.sidebar_collapsed = false;
            self.auto_collapsed = false;
            self.sidebar_anim = None;
        }
    }

    /// Whether side rails should stack under the content (window narrower than `RAIL_STACK_W`).
    pub fn narrow_rail(&self) -> bool {
        self.win_w < RAIL_STACK_W
    }

    /// Whether the window is a phone's (narrower than `PHONE_W`).
    pub fn phone(&self) -> bool {
        self.win_w < PHONE_W
    }

    /// Whether a phone's window is cut short, as when its keyboard is open.
    pub fn phone_short(&self) -> bool {
        self.phone() && self.win_h < PHONE_SHORT_H
    }

    /// Collapse or expand with the slow tween.
    pub fn toggle_sidebar(&mut self) {
        self.auto_collapsed = false;
        let from = self.sidebar_width_now();
        self.sidebar_collapsed = !self.sidebar_collapsed;
        let to = if self.sidebar_collapsed {
            0.
        } else {
            self.sidebar_w
        };
        self.sidebar_anim = Some((Instant::now(), from, to));
        self.dirty = true;
    }

    /// Apply the persisted window-level state (sidebar) of `ws`.
    pub fn restore_sidebar(&mut self, s: &WindowState) {
        self.sidebar_w = s.sidebar_w.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        self.sidebar_collapsed = s.sidebar_collapsed;
        self.sidebar_anim = None;
        self.rail_w = s.rail_w.clamp(RAIL_MIN, RAIL_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: u128) -> Route {
        Route {
            view: View::Team(Uuid::from_u128(n)),
            detail: None,
        }
    }

    #[test]
    fn narrow_window_collapses_sidebar_once_and_restores_it() {
        let mut n = NavState::new(r(1));
        n.fit_sidebar(1440.);
        assert!(!n.sidebar_collapsed && !n.narrow_rail());
        n.fit_sidebar(960.);
        assert!(n.sidebar_collapsed && n.auto_collapsed && n.narrow_rail());
        n.fit_sidebar(990.);
        assert!(n.sidebar_collapsed);
        n.fit_sidebar(1200.);
        assert!(!n.sidebar_collapsed && !n.auto_collapsed);
        // A manual toggle while narrow sticks, and widening does not override it.
        n.fit_sidebar(900.);
        n.toggle_sidebar();
        assert!(!n.sidebar_collapsed);
        n.fit_sidebar(800.);
        n.fit_sidebar(1200.);
        assert!(!n.sidebar_collapsed);
    }

    #[test]
    fn push_back_forward() {
        let mut h = History::new(Route {
            view: View::Inbox,
            detail: None,
        });
        assert!(!h.can_back() && !h.can_forward());
        assert!(h.push(r(1)));
        assert!(h.push(r(2)));
        assert_eq!(h.back(), Some(r(1)));
        assert_eq!(h.back().map(|x| x.view), Some(View::Inbox));
        assert_eq!(h.back(), None);
        assert_eq!(h.forward(), Some(r(1)));
        assert_eq!(h.forward(), Some(r(2)));
        assert_eq!(h.forward(), None);
    }

    #[test]
    fn push_truncates_forward_entries() {
        let mut h = History::new(r(0));
        h.push(r(1));
        h.push(r(2));
        h.back();
        h.back();
        assert!(h.can_forward());
        h.push(r(9));
        assert!(!h.can_forward());
        assert_eq!(h.len(), 2);
        assert_eq!(h.back(), Some(r(0)));
    }

    #[test]
    fn pushing_the_current_route_is_a_no_op() {
        let mut h = History::new(r(0));
        assert!(!h.push(r(0)));
        assert_eq!(h.len(), 1);
        h.push(r(1));
        assert!(!h.push(r(1)));
        assert_eq!(h.len(), 2);
    }

    #[test]
    fn detail_is_part_of_the_route() {
        let mut h = History::new(r(0));
        let with = Route {
            detail: Some(Uuid::from_u128(5)),
            ..r(0)
        };
        assert!(h.push(with.clone()));
        assert_eq!(h.back(), Some(r(0)));
        assert_eq!(h.forward(), Some(with));
    }

    #[test]
    fn history_is_capped() {
        let mut h = History::new(r(0));
        for n in 1..=250 {
            h.push(r(n));
        }
        assert_eq!(h.len(), HISTORY_CAP);
        assert_eq!(*h.current(), r(250));
    }

    #[test]
    fn route_keys_round_trip() {
        let id = Uuid::from_u128(42);
        for v in [
            View::MyIssues,
            View::Inbox,
            View::Team(id),
            View::Board(id),
            View::Projects,
            View::Cycles,
            View::Views,
            View::TeamProjects(id),
            View::TeamCycles(id),
            View::TeamViews(id),
            View::Project(id),
            View::Initiatives,
            View::Initiative(id),
            View::Cycle(id),
            View::Saved(id),
            View::Settings(SettingsPage::Members),
            View::Search,
        ] {
            assert_eq!(parse_route_key(&route_key(&v)), Some(v));
        }
        assert_eq!(parse_route_key("team:nope"), None);
        assert_eq!(parse_route_key("???"), None);
    }

    #[test]
    fn sidebar_width_is_clamped_and_sections_toggle() {
        let mut n = NavState::new(r(0));
        n.set_sidebar_w(50.);
        assert_eq!(n.sidebar_w, SIDEBAR_MIN);
        n.set_sidebar_w(999.);
        assert_eq!(n.sidebar_w, SIDEBAR_MAX);
        assert!(n.is_open(SECTION_TEAMS));
        assert!(!n.toggle_section(SECTION_TEAMS));
        assert!(!n.is_open(SECTION_TEAMS));
        assert!(n.toggle_section(SECTION_TEAMS));
    }
}
