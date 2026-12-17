//! Root view of the app window: layout (sidebar + main pane), action wiring and overlay layers.
//!
//! Owns: `Tracklet::render_main_pane` and `impl Render for Tracklet`.
//! Entry points: `Render::render` (window root), `main_pane`. Layout: title bar over sidebar frame |
//! nav bar over main pane.
//! Depends on: `action_wiring` (keyboard actions), `overlays_layer`, `invite_prompt` (invitation
//! link confirmation), screens' `render_*` methods.

mod action_wiring;
mod invite_prompt;
mod overlays_layer;

use super::*;
use crate::i18n;
use crate::screens::projects::DetailTab;

use overlays_layer::attach_layers;

impl Tracklet {
    /// Main pane: the view, arriving with its page transition. Pages with their own header move
    /// as a whole; list views keep the header still and move only the rows under it.
    pub(crate) fn render_main_pane(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let page = match self.view.clone() {
            View::Settings(p) => Some(self.render_settings_page(p, cx)),
            View::Inbox => Some(self.render_inbox(cx)),
            View::Search => Some(self.render_search(cx)),
            View::Archive(t) => Some(self.render_archive_page(t, cx)),
            View::Documents(team) => Some(self.render_documents(team, cx)),
            View::Document(id) => Some(self.render_document(id, cx)),
            View::Drafts => Some(self.render_drafts(cx)),
            View::Agent(chat) => Some(self.render_agent(chat, cx)),
            View::Pulse => Some(self.render_pulse(cx)),
            View::Dashboards => Some(self.render_dashboards(cx)),
            View::Dashboard(id) => Some(self.render_dashboard(id, cx)),
            View::Projects | View::TeamProjects(_) => Some(self.render_projects(cx)),
            View::Cycles | View::TeamCycles(_) => Some(self.render_cycles(cx)),
            View::Views | View::TeamViews(_) => Some(self.render_views_page(cx)),
            View::Project(id) => Some(self.render_project_detail(id, cx)),
            View::Initiatives => Some(self.render_initiatives(cx)),
            View::Initiative(id) => Some(self.render_initiative_detail(id, cx)),
            View::Cycle(id) => Some(self.render_cycle_detail(id, cx)),
            View::MyIssues => Some(self.render_my_issues(cx)),
            _ => None,
        };
        if let Some(page) = page {
            return pane(page);
        }
        let content = match self.view.clone() {
            View::Gallery => self.render_gallery(cx),
            _ => self.render_issues(cx),
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.render_list_header(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(content),
            )
            .into_any_element()
    }
}

/// The box a whole page or an open issue fills. No transition: the new page shows at once.
fn pane(content: AnyElement) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .child(content)
        .into_any_element()
}

impl Render for Tracklet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        shared::presence::next_frame();
        let now = web_time::Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32() * 1000.0;
        self.last_frame = now;
        if dt < 250.0 {
            self.frame_ms = self.frame_ms * 0.9 + dt * 0.1;
            if !crate::frames::manual() {
                crate::frames::record(dt);
            }
        }
        if !self.first_paint_reported {
            self.first_paint_reported = true;
            eprintln!(
                "first paint: {:.0} ms after process start",
                self.started.elapsed().as_secs_f64() * 1000.0
            );
        }
        self.nav
            .fit_sidebar(f32::from(window.viewport_size().width));
        self.nav.win_h = f32::from(window.viewport_size().height);
        let t = theme(cx);
        if let Some(v) = self.nav.pending_view.take() {
            self.set_view(v, window, cx);
        }
        // Opening/closing an issue anywhere is a history step; a cold start restores scroll once rows exist.
        self.sync_history();
        self.apply_pending_scroll();
        self.release_orphan_focus(window, cx);
        if matches!(self.view, View::Settings(_)) {
            self.settings_track_focus(window, cx);
        }
        if matches!(self.view, View::Agent(_)) {
            self.agent_track_focus(window, cx);
        }
        let in_settings = matches!(self.view, View::Settings(_));
        let sidebar = match self.view {
            View::Settings(p) => self.render_settings_nav(p, cx),
            _ => self.render_sidebar(cx),
        };
        let sidebar = self.render_sidebar_frame(sidebar, !in_settings, window, cx);
        let early = self.collect_early_layers(window, cx);
        // Page transitions compare what shows now with the previous frame.
        ui::motion::begin_frame();
        let detail = self.render_issue_detail(cx);
        let main = match detail {
            Some(d) => pane(d),
            None => self.render_main_pane(cx),
        };
        let insights = self.render_insights_dock(window, cx);
        let late = self.collect_late_layers(window, cx);
        let list_ctx = if in_settings {
            // No list here: its Enter and Space would take the keys from the page's buttons.
            "SettingsPage"
        } else if self.showing_board() && self.view == View::MyIssues {
            // Its tabs keep their number keys.
            "IssueList Board MyIssues"
        } else if self.showing_board() {
            "IssueList Board"
        } else if matches!(self.view, View::Inbox) {
            "IssueList Inbox"
        } else if matches!(self.view, View::Triage(_)) {
            "IssueList Triage"
        } else if matches!(self.view, View::MyIssues) {
            "IssueList MyIssues"
        } else if matches!(self.view, View::Project(_)) && self.proj.tab == DetailTab::Overview {
            "IssueList ProjectOverview"
        } else {
            "IssueList"
        };
        let root = div()
            .id("root")
            .key_context("Tracklet")
            .font_family(ui::FONT_UI)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(t.colors.window)
            .text_color(t.colors.text)
            .text_size(t.text.body);
        let root = Self::wire_global_actions(root, cx);
        let root = Self::wire_issue_actions(root, cx);
        let root = Self::wire_navigation_actions(root, cx);
        let root = Self::wire_screen_actions(root, cx);
        let root = Self::wire_issue_feature_actions(root, cx);
        let root = Self::wire_shell_actions(root, cx);
        let root = Self::wire_list_actions(root, cx);
        let root = Self::wire_insights_toggle(root, cx);
        let root = Self::wire_sidebar_resize(root, cx);
        let root = Self::wire_rail_resize(root, cx);
        let title_bar = self.render_title_bar(window, cx);
        // The inbox heads its two columns itself, and a settings page carries its own title.
        let headed = self.detail.is_none() && matches!(self.view, View::Inbox | View::Settings(_));
        let nav_bar = (!headed).then(|| self.render_nav_bar(cx));
        let page = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .pb(px(metrics::INSET))
            .pr(px(metrics::INSET))
            // With the sidebar gone the page keeps off the window's left edge too.
            .pl(px((metrics::INSET - self.nav.sidebar_width_now()).max(0.)))
            .child(
                div()
                    .id("list-area")
                    // Holds the keyboard: the row under its cursor is announced from here.
                    .role(gpui::Role::Group)
                    .aria_label(i18n::t(i18n::MAC_MENU_PAGE))
                    .key_context(list_ctx)
                    .track_focus(&self.focus)
                    .size_full()
                    .flex()
                    .rounded(t.radii.lg)
                    .overflow_hidden()
                    .border_1()
                    .border_color(t.colors.border_subtle)
                    .flex_col()
                    .bg(t.colors.canvas)
                    .children(nav_bar)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .flex()
                            .child(main)
                            .children(insights),
                    ),
            );
        // Read-only text is selected through one layer under everything that shows.
        let root = root.child(ui::selection_layer()).child(title_bar).child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .children(sidebar)
                .child(page),
        );
        let root = attach_layers(root, late, early);
        self.bind_filter_actions(root, cx)
    }
}
