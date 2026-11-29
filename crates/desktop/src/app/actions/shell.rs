//! Shell state: sidebar collapse/resize, sections, workspace switching, window-state persistence.
//!
//! Owns: `impl Tracklet` methods for the app frame. Entry points: `toggle_sidebar`,
//! `restore_window_state`, `shell_tick`, `switch_workspace`, `refresh_workspaces`.
//! Depends on: `services::window_state` (file), `services::api_client` (workspace list).
//! Not allowed: rendering.
use crate::app::{AppEvent, Tracklet, WorkspaceInfo, parse_route_key, route_key, team_folder_key};
use crate::services::window_state::{self, WinBounds, WindowState};
use gpui::{Context, Window, WindowBounds};
use model::ModelKind;
use uuid::Uuid;

impl Tracklet {
    /// Collapse or expand the sidebar (`[`), with the slow width tween.
    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.nav.toggle_sidebar();
        cx.notify();
    }
    /// Live resize from the drag handle (clamped 200..360, no animation).
    pub fn set_sidebar_width(&mut self, w: f32, cx: &mut Context<Self>) {
        self.nav.set_sidebar_w(w);
        cx.notify();
    }
    /// Double click on the handle: back to the default width.
    pub fn reset_sidebar_width(&mut self, cx: &mut Context<Self>) {
        self.set_sidebar_width(window_state::SIDEBAR_DEFAULT, cx);
    }
    /// Open or close a sidebar section.
    pub fn toggle_nav_section(&mut self, key: &str, cx: &mut Context<Self>) {
        self.nav.toggle_section(key);
        cx.notify();
    }

    /// Whether a team's sidebar folder is open. Unless the user chose otherwise it is closed,
    /// except for the team on screen, the only team there is, and one whose triage queue waits.
    pub fn team_folder_open(&self, team: Uuid) -> bool {
        let by_default = self.lookup.teams.len() == 1
            || self.team_on_screen(team)
            || self.triage_waiting(team) > 0;
        self.nav.folder_open(&team_folder_key(team), by_default)
    }

    /// Open or close a team's sidebar folder, and keep that choice.
    pub fn toggle_team_folder(&mut self, team: Uuid, cx: &mut Context<Self>) {
        let open = !self.team_folder_open(team);
        self.nav.set_folder(&team_folder_key(team), open);
        cx.notify();
    }

    /// Whether the page showing belongs to `team`.
    fn team_on_screen(&self, team: Uuid) -> bool {
        use crate::data::View;
        let of = match self.view {
            View::Saved(v) => self.view_team(v),
            View::Cycle(c) => self
                .lookup
                .cycles
                .iter()
                .find(|x| x.id == c)
                .map(|x| x.team),
            View::Project(_) => self.nav.projects_scope,
            ref view => view.team(),
        };
        of == Some(team)
    }

    /// Issues waiting to be accepted into `team` (none where its triage is off).
    pub fn triage_waiting(&self, team: Uuid) -> usize {
        let now = crate::data::display_now_ms();
        self.lookup
            .triage
            .keys()
            .filter(|i| self.lookup.in_queue(team, **i, now, false))
            .count()
    }

    /// Id of the workspace this window is connected to.
    pub fn workspace_id(&self) -> Uuid {
        self.sync.config().workspace_id
    }

    /// Apply what was persisted last time: sidebar, favourites, display options, last route.
    pub fn restore_window_state(
        &mut self,
        s: &WindowState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.nav.restore_sidebar(s);
        let Some(ws) = s.workspaces.get(&self.workspace_id().to_string()) else {
            return;
        };
        self.nav.memory = ws.routes.clone();
        self.nav.collapsed = ws.collapsed.iter().cloned().collect();
        self.nav.opened = ws.opened.iter().cloned().collect();
        self.nav.favorites.items = ws.favorites.clone();
        self.nav.favorites.touched = ws.favorites_touched;
        self.nav.board_teams = ws.board_teams.iter().copied().collect();
        self.nav.board_pages = ws.board_pages.iter().cloned().collect();
        if let Ok(d) = serde_json::from_str(&ws.display) {
            self.fx.display = d;
            self.nav.display_json = ws.display.clone();
        }
        if let Some(v) = parse_route_key(&ws.last_route)
            && self.route_exists(&v)
        {
            self.enter_view(v, window, cx);
            if let Some(id) = ws.last_detail
                && self
                    .sync
                    .read(|c| c.pool.get(ModelKind::Issue, id).is_some())
            {
                self.open_detail(id, window, cx);
            }
            self.nav.history = crate::app::History::new(self.current_route());
        } else {
            self.rebuild_query(cx);
        }
        self.restore_tabs(&ws.pinned_tabs);
        cx.notify();
    }

    /// Whether the entity a restored route points at still exists.
    pub(super) fn route_exists(&self, v: &crate::data::View) -> bool {
        use crate::data::View;
        let l = &self.lookup;
        if let Some(t) = v.team() {
            return l.team(t).is_some();
        }
        match v {
            View::Project(p) => l.projects.iter().any(|x| x.id == *p),
            View::Cycle(c) => l.cycles.iter().any(|x| x.id == *c),
            View::Saved(s) => l.views.iter().any(|x| x.0 == *s),
            _ => true,
        }
    }

    /// The window state to write: this window's values merged into what other workspaces stored.
    pub fn window_state_snapshot(&self) -> WindowState {
        let mut s = window_state::load();
        s.bounds = self.nav.bounds;
        s.sidebar_w = self.nav.sidebar_w;
        s.rail_w = self.nav.rail_w;
        s.sidebar_collapsed = self.nav.sidebar_collapsed && !self.nav.auto_collapsed;
        let w = s.workspace_mut(self.workspace_id());
        w.last_route = route_key(&self.view);
        w.last_detail = self.detail.as_ref().map(|d| d.id);
        w.routes = self.nav.memory.clone();
        w.favorites = self.nav.favorites.items.clone();
        w.favorites_touched = self.nav.favorites.touched;
        w.collapsed = self.nav.collapsed.iter().cloned().collect();
        w.opened = self.nav.opened.iter().cloned().collect();
        w.board_teams = self.nav.board_teams.iter().copied().collect();
        w.board_pages = self.nav.board_pages.iter().cloned().collect();
        w.pinned_tabs = self.pinned_tabs();
        w.display = serde_json::to_string(&self.list_display()).unwrap_or_default();
        s
    }

    /// Every 500 ms: refresh bounds and memory, write the file when something changed.
    pub fn shell_tick(&mut self, window: &Window) {
        self.sync_history();
        self.remember_view();
        let b = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
        };
        let wb = WinBounds {
            x: f32::from(b.0.origin.x),
            y: f32::from(b.0.origin.y),
            w: f32::from(b.0.size.width),
            h: f32::from(b.0.size.height),
            maximized: b.1,
        };
        // A maximized window keeps the last normal size.
        let wb = match (self.nav.bounds, wb.maximized) {
            (Some(old), true) => WinBounds {
                maximized: true,
                ..old
            },
            _ => wb,
        };
        if self.nav.bounds != Some(wb) {
            self.nav.bounds = Some(wb);
            self.nav.dirty = true;
        }
        let disp = serde_json::to_string(&self.list_display()).unwrap_or_default();
        if disp != self.nav.display_json {
            self.nav.display_json = disp;
            self.nav.dirty = true;
        }
        self.persist_window_state();
    }

    /// Quit / window close: record the current route and write `window.json` now, whatever the
    /// 500 ms tick has not flushed yet. Uses the bounds of the last tick (the window is gone).
    pub fn flush_window_state(&mut self) {
        self.sync_history();
        self.remember_view();
        self.nav.dirty = true;
        self.persist_window_state();
    }

    /// Write `window.json` if the app persists and something changed.
    pub fn persist_window_state(&mut self) {
        if self.nav.persist && self.nav.dirty {
            self.nav.dirty = false;
            window_state::save(&self.window_state_snapshot());
        }
    }

    /// Open or close the workspace switcher; opening refreshes the list.
    pub fn toggle_workspace_menu(&mut self, cx: &mut Context<Self>) {
        let just_closed = self
            .nav
            .ws_menu_closed
            .is_some_and(|t| t.elapsed() < ui::motion::SLOW);
        if !self.nav.ws_menu && just_closed {
            return;
        }
        self.nav.ws_menu = !self.nav.ws_menu;
        if self.nav.ws_menu {
            self.refresh_workspaces(cx);
        }
        cx.notify();
    }
    /// Close the switcher (outside click, Esc).
    pub fn close_workspace_menu(&mut self, cx: &mut Context<Self>) {
        if self.nav.ws_menu {
            self.nav.ws_menu = false;
            self.nav.ws_menu_closed = Some(web_time::Instant::now());
            cx.notify();
        }
    }
    /// Fetch the account's workspaces (`GET /me`) in the background.
    pub fn refresh_workspaces(&mut self, cx: &mut Context<Self>) {
        let f = crate::api_client::ApiClient::from_sync(&self.sync).workspaces();
        cx.spawn(async move |this, cx| {
            if let Ok(list) = f.await {
                let _ = this.update(cx, |t, cx| {
                    t.nav.workspaces = list
                        .into_iter()
                        .map(|(id, slug, name)| WorkspaceInfo { id, slug, name })
                        .collect();
                    cx.notify();
                });
            }
        })
        .detach();
    }
    /// Reconnect to workspace `id` (the window root owns the session and does the connect).
    pub fn switch_workspace(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.nav.ws_menu = false;
        if id == self.workspace_id() {
            return cx.notify();
        }
        self.sync_history();
        self.remember_view();
        self.nav.dirty = true;
        self.persist_window_state();
        cx.emit(AppEvent::SwitchWorkspace(id));
    }
    /// "Create workspace": the window root shows the onboarding workspace step.
    pub fn new_workspace(&mut self, cx: &mut Context<Self>) {
        self.nav.ws_menu = false;
        self.persist_window_state();
        cx.emit(AppEvent::NewWorkspace);
    }
    /// "Log out": the window root ends the session and shows sign-in.
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.nav.ws_menu = false;
        self.persist_window_state();
        cx.emit(AppEvent::SignOut);
    }
}
