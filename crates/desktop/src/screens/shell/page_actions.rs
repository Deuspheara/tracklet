//! What each page puts in the location bar: the menus and states that belong to its name (left),
//! and its actions (right). The buttons themselves live with their screens.
//!
//! Owns: `render_page_lead`, `render_page_actions`.
//! Entry points: called from `nav_bar`.
//! Depends on: the `render_*_lead` / `render_*_actions` method of each screen.
use super::*;

impl Tracklet {
    /// Beside the page's name: its menu, and what is worth knowing about it.
    pub(super) fn render_page_lead(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some(issue) = self.detail.as_ref().map(|d| d.id) {
            return self.render_issue_bar_lead(issue, cx);
        }
        match self.view {
            View::Project(id) => self.render_project_lead(id, cx),
            View::Initiative(id) => self.render_initiative_lead(id, cx),
            View::Cycle(id) => self.render_cycle_lead(id, cx),
            View::Document(id) => self.render_document_lead(id, cx),
            View::Dashboard(id) => self.render_dashboard_lead(id, cx),
            _ => vec![],
        }
    }

    /// At the right end of the bar.
    pub(super) fn render_page_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some(issue) = self.detail.as_ref().map(|d| d.id) {
            return self.render_issue_bar_actions(issue, cx);
        }
        match self.view {
            View::Saved(id) => self.render_saved_view_actions(id, cx),
            View::Projects | View::TeamProjects(_) => self.render_projects_actions(cx),
            View::Project(id) => self.render_project_actions(id, cx),
            View::Initiatives => self.render_initiatives_actions(cx),
            View::Initiative(id) => self.render_initiative_actions(id, cx),
            View::Cycles | View::TeamCycles(_) => self.render_cycles_actions(cx),
            View::Cycle(id) => self.render_cycle_actions(id, cx),
            View::Views | View::TeamViews(_) => self.render_views_actions(cx),
            View::Documents(team) => self.render_documents_actions(team, cx),
            View::Document(id) => self.render_document_actions(id, cx),
            View::Dashboards => self.render_dashboards_actions(cx),
            View::Agent(_) => self.render_agent_actions(cx),
            _ => vec![],
        }
    }
}
