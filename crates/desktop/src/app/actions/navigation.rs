//! Navigation: current view/team/targets, back/forward history, route memory, selection movement, closing overlays.
//! Owns: `impl Tracklet` methods for this concern. Entry points: set_view, go_back, go_forward, sync_history, select_delta, close_overlay.
use crate::app::{NavCmd, Overlay, PaletteCmd, Route, Tracklet, route_key};
use crate::data::View;
use crate::data::*;
use crate::i18n;
use crate::services::window_state::RouteMemory;
use gpui::{Context, Window};
use model::*;
use uuid::Uuid;

impl Tracklet {
    pub fn current_id(&self) -> Option<Uuid> {
        self.query.ids().get(self.cursor).copied()
    }
    /// Targets for an action: the multi-selection, else the cursor (or the open issue).
    pub fn targets(&self) -> Vec<Uuid> {
        if !self.multi.is_empty() {
            return self.multi.iter().copied().collect();
        }
        if let Some(d) = &self.detail {
            return vec![d.id];
        }
        self.current_id().into_iter().collect()
    }
    /// The route showing now: the view plus the open issue, if any.
    pub fn current_route(&self) -> Route {
        Route {
            view: self.view.clone(),
            detail: self.detail.as_ref().map(|d| d.id),
        }
    }
    /// Navigate to `v`: remember where the current view was, restore what `v` remembers, record history.
    pub fn set_view(&mut self, v: View, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_view();
        self.remember_project_path(&v);
        if v == self.view {
            // Clicking the active destination resets it (filters, cursor, scroll).
            self.nav.memory.remove(&route_key(&v));
        }
        self.enter_view(v, window, cx);
        self.sync_history();
        // On a phone the sidebar covers most of the page it just opened.
        if self.nav.phone() && !self.nav.sidebar_collapsed {
            self.nav.toggle_sidebar();
        }
    }
    /// Going to a project: note whether the way there is through an initiative (its page, or a
    /// sibling project of that path).
    fn remember_project_path(&mut self, to: &View) {
        let View::Project(project) = *to else { return };
        let through = match self.view {
            View::Initiative(i) => Some(i),
            View::Project(p) if p == project => return,
            View::Project(p) => self
                .project_path(p)
                .filter(|i| self.initiative_project_ids(*i).contains(&project)),
            _ => None,
        };
        match through {
            Some(i) => self.nav.initiative_paths.insert(project, i),
            None => self.nav.initiative_paths.remove(&project),
        };
    }
    /// The initiative the page of `project` was reached through, while it still holds it.
    pub(crate) fn project_path(&self, project: Uuid) -> Option<Uuid> {
        let i = *self.nav.initiative_paths.get(&project)?;
        let holds = self.initiative(i).is_some_and(|r| !r.deleted)
            && self.initiative_has_project(i, project);
        holds.then_some(i)
    }
    /// Show `v` with its remembered filters, cursor and scroll (no history change).
    pub(in crate::app) fn enter_view(
        &mut self,
        v: View,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // New issues and the team pages follow the team on screen, a team's saved view included.
        let team = match v {
            View::Saved(id) => self.view_team(id),
            _ => v.team(),
        };
        if let Some(t) = team {
            self.team_pref = Some(t);
        }
        // The list / board choice of a team is the one last used.
        match v {
            View::Board(t) => self.nav.dirty |= self.nav.board_teams.insert(t),
            View::Team(t) => self.nav.dirty |= self.nav.board_teams.remove(&t),
            _ => {}
        }
        match v {
            View::TeamProjects(t) => self.nav.projects_scope = Some(t),
            View::Project(_) => {}
            _ => self.nav.projects_scope = None,
        }
        if self.detail.is_some() {
            self.close_detail(window, cx);
        }
        let mem = self
            .nav
            .memory
            .get(&route_key(&v))
            .cloned()
            .unwrap_or_default();
        self.close_saved_view_state();
        self.close_team_display();
        self.reset_initiative_page();
        // A key made on the Connect agents page goes when the page is left, by any way.
        if self.view == View::Settings(SettingsPage::Connect) && v != self.view {
            self.settings.connect.forget_key();
        }
        self.view = v;
        self.filter = if mem.filter.is_empty() {
            Filter::default()
        } else {
            Filter::from_json(&mem.filter)
        };
        if let View::Saved(id) = self.view {
            self.open_saved_view_state(id, &mem.view_draft);
        }
        self.open_team_display();
        if let View::Settings(page) = self.view {
            self.settings_load_remote(page, cx);
        }
        self.multi.clear();
        // Both start at the top on every visit.
        self.board_ui.lanes.set_offset(Default::default());
        self.my_ui.activity_scroll.set_offset(Default::default());
        self.rebuild_query(cx);
        self.cursor = mem.cursor.min(self.issue_count.saturating_sub(1));
        self.nav.pending_scroll =
            (mem.scroll_item > 0 || mem.scroll_px > 0.).then_some((mem.scroll_item, mem.scroll_px));
        self.apply_pending_scroll();
        window.focus(&self.focus, cx);
        self.open_document_page(window, cx);
        if let View::Agent(chat) = self.view {
            self.enter_agent(chat, window, cx);
        }
        cx.notify();
    }
    /// Record the current view's filters, cursor and scroll in the route memory.
    pub fn remember_view(&mut self) {
        let off = self.list_state.logical_scroll_top();
        let list = matches!(self.view, View::Team(_) | View::Saved(_) | View::MyIssues);
        let mem = RouteMemory {
            filter: if self.filter.is_empty() {
                String::new()
            } else {
                self.filter.to_json()
            },
            cursor: self.cursor,
            scroll_item: if list { off.item_ix } else { 0 },
            scroll_px: if list {
                f32::from(off.offset_in_item)
            } else {
                0.
            },
            view_draft: self.saved_view_draft(),
        };
        let key = route_key(&self.view);
        if self.nav.memory.get(&key) != Some(&mem) {
            self.nav.memory.insert(key, mem);
            self.nav.dirty = true;
        }
    }
    /// Scroll to the remembered offset once the list has rows (a cold start hydrates first).
    pub fn apply_pending_scroll(&mut self) {
        let Some((item, px_)) = self.nav.pending_scroll else {
            return;
        };
        let n = self.items.len();
        if n == 0 {
            return;
        }
        self.nav.pending_scroll = None;
        let (item, px_) = if item >= n { (n - 1, 0.) } else { (item, px_) };
        self.list_state.scroll_to(gpui::ListOffset {
            item_ix: item,
            offset_in_item: gpui::px(px_),
        });
    }
    /// Record the current route in the history (called after navigation and on every frame, so
    /// opening or closing an issue anywhere is captured).
    pub fn sync_history(&mut self) {
        let r = self.current_route();
        if self.nav.history.push(r) {
            self.nav.dirty = true;
        }
    }
    /// Go to the previous route (`Cmd-[`, mouse back).
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_history();
        self.remember_view();
        if let Some(r) = self.nav.history.back() {
            self.apply_route(r, window, cx);
        }
    }
    /// Go to the next route after going back (`Cmd-]`, mouse forward).
    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_history();
        self.remember_view();
        if let Some(r) = self.nav.history.forward() {
            self.apply_route(r, window, cx);
        }
    }
    /// Show a history entry without touching the history itself.
    pub(super) fn apply_route(&mut self, r: Route, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != r.view {
            self.enter_view(r.view, window, cx);
        }
        match r.detail {
            Some(id) if self.detail.as_ref().map(|d| d.id) != Some(id) => {
                self.open_detail(id, window, cx)
            }
            None if self.detail.is_some() => self.close_detail(window, cx),
            _ => {}
        }
        self.nav.dirty = true;
        cx.notify();
    }
    /// A team's issues in the layout last used for that team.
    pub fn team_issues_view(&self, team: Uuid) -> View {
        if self.nav.board_teams.contains(&team) {
            View::Board(team)
        } else {
            View::Team(team)
        }
    }
    /// "Back to app" of the settings area: the page the user came from.
    pub fn leave_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to = self
            .nav
            .history
            .last_view_where(|v| !matches!(v, View::Settings(_)))
            .or_else(|| self.current_team().map(|t| self.team_issues_view(t)))
            .unwrap_or(View::MyIssues);
        self.set_view(to, window, cx);
    }
    /// List <-> board for the page showing (`Shift-V`).
    pub fn toggle_list_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.view {
            View::Team(t) => self.set_view(View::Board(t), window, cx),
            View::Board(t) => self.set_view(View::Team(t), window, cx),
            _ if self.offers_board() => {
                let board = !self.showing_board();
                self.set_layout_mode(board, window, cx);
            }
            _ => {}
        }
    }
    /// Palette entries for history, sidebar, links, favourites and workspaces.
    pub(crate) fn nav_palette_items(&self, act: &mut impl FnMut(&str, &str, PaletteCmd)) {
        let mut nav = |label: &str, hint: &str, c: NavCmd| act(label, hint, PaletteCmd::Nav(c));
        if self.nav.history.can_back() {
            nav(i18n::t(i18n::MAC_SHELL_GO_BACK), "⌘[", NavCmd::Back);
        }
        if self.nav.history.can_forward() {
            nav(i18n::t(i18n::MAC_SHELL_GO_FORWARD), "⌘]", NavCmd::Forward);
        }
        nav(
            i18n::t(i18n::MAC_SHELL_TOGGLE_SIDEBAR),
            "[",
            NavCmd::ToggleSidebar,
        );
        nav(i18n::t(i18n::MAC_SHELL_NEW_TAB), "⌘T", NavCmd::NewTab);
        if self.nav.tabs.list().len() > 1 {
            nav(i18n::t(i18n::MAC_SHELL_CLOSE_TAB), "⌘W", NavCmd::CloseTab);
            nav(i18n::t(i18n::MAC_SHELL_NEXT_TAB), "⌃Tab", NavCmd::NextTab);
        }
        nav(
            i18n::t(i18n::MAC_SHELL_PIN_OR_UNPIN_THIS_TAB),
            "",
            NavCmd::PinTab,
        );
        if self.offers_board() {
            nav(
                i18n::t(i18n::MAC_SHELL_SWITCH_BETWEEN_LIST_AND_BOARD),
                "⇧V",
                NavCmd::ToggleListBoard,
            );
        }
        nav(
            i18n::t(i18n::MAC_SHELL_OPEN_LINK_FROM_CLIPBOARD),
            "",
            NavCmd::OpenLinkFromClipboard,
        );
        nav(i18n::t(i18n::MAC_SHELL_COPY_LINK), "⌥⌘L", NavCmd::CopyLink);
        nav(
            i18n::t(i18n::MAC_SHELL_COPY_GIT_BRANCH_NAME),
            "⇧⌘.",
            NavCmd::CopyGitBranch,
        );
        if let Some((k, id)) = self.favorite_target() {
            let on = self.nav.favorites.contains(k, id);
            nav(
                if on {
                    i18n::t(i18n::MAC_SHELL_REMOVE_FROM_FAVORITES)
                } else {
                    i18n::t(i18n::MAC_SHELL_ADD_TO_FAVORITES)
                },
                "",
                NavCmd::ToggleFavorite,
            );
        }
        nav(
            i18n::t(i18n::MAC_SHELL_SWITCH_WORKSPACE2),
            "⌥⌘W",
            NavCmd::OpenWorkspaceSwitcher,
        );
        for w in &self.nav.workspaces {
            if w.id != self.workspace_id() {
                nav(
                    &i18n::fill(i18n::t(i18n::MAC_SHELL_SWITCH_TO), "name", &w.name),
                    "",
                    NavCmd::SwitchWorkspace(w.id),
                );
            }
        }
        nav(
            i18n::t(i18n::MAC_SHELL_CREATE_WORKSPACE),
            "",
            NavCmd::NewWorkspace,
        );
        nav(i18n::t(i18n::MAC_SHELL_LOG_OUT), "", NavCmd::SignOut);
    }
    /// Run a navigation / shell palette command.
    pub fn run_nav_cmd(&mut self, c: NavCmd, window: &mut Window, cx: &mut Context<Self>) {
        match c {
            NavCmd::Back => self.go_back(window, cx),
            NavCmd::Forward => self.go_forward(window, cx),
            NavCmd::NewTab => self.new_tab(window, cx),
            NavCmd::CloseTab => self.close_tab(None, window, cx),
            NavCmd::NextTab => self.step_tab(1, window, cx),
            NavCmd::PinTab => self.toggle_tab_pin(None, cx),
            NavCmd::ToggleSidebar => self.toggle_sidebar(cx),
            NavCmd::ToggleListBoard => self.toggle_list_board(window, cx),
            NavCmd::OpenLinkFromClipboard => self.open_link_from_clipboard(window, cx),
            NavCmd::CopyLink => self.copy_link(cx),
            NavCmd::CopyGitBranch => self.copy_git_branch(cx),
            NavCmd::ToggleFavorite => self.toggle_favorite_current(cx),
            NavCmd::SwitchWorkspace(id) => self.switch_workspace(id, cx),
            NavCmd::NewWorkspace => self.new_workspace(cx),
            NavCmd::OpenWorkspaceSwitcher => self.toggle_workspace_menu(cx),
            NavCmd::SignOut => self.sign_out(cx),
        }
    }
    pub fn current_team(&self) -> Option<Uuid> {
        self.view
            .team()
            .or(self.team_pref)
            .or_else(|| self.lookup.teams.first().map(|t| t.id))
    }
    // ------------------------------------------------------------------ navigation & actions
    pub fn select_delta(&mut self, d: isize, cx: &mut Context<Self>) {
        if matches!(self.view, View::Inbox) {
            return self.move_notification_selection(d, cx);
        }
        if matches!(self.view, View::Initiatives | View::Initiative(_)) {
            return self.move_initiative_cursor(d, cx);
        }
        if self.showing_board() {
            return self.move_board_cursor(0, d, cx);
        }
        if self.issue_count == 0 {
            return;
        }
        let n = (self.cursor as isize + d).clamp(0, self.issue_count as isize - 1) as usize;
        self.cursor = n;
        if let Some(pos) = self.issue_pos.get(n) {
            self.list_state.scroll_to_reveal_item(*pos);
        }
        // Predictive prefetch: comments and history of the focused issue and the next three.
        let ids = self.query.ids().to_vec();
        self.sync.prefetch_focus(&ids, n);
        cx.notify();
    }
    // ------------------------------------------------------------------ overlays
    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stash_overlay_exit();
        self.overlay = Overlay::None;
        self.create = None;
        self.picker = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }
    pub fn identifier_of(&self, id: Uuid) -> String {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .map(|r| self.lookup.identifier(r))
                .unwrap_or_default()
        })
    }
}
