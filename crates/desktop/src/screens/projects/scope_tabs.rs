//! Header tabs of the projects page: "All projects" and one per team. Each is a real page, so the
//! sidebar, the breadcrumbs and back / forward follow.
//! Owns: `render_project_scope_tabs`, `render_projects_empty`.
//! Entry points: called from `render_projects`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// "All projects" followed by a tab per team, the page showing selected.
    pub(super) fn render_project_scope_tabs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let here = self.view.team();
        let pages = std::iter::once((i18n::t(i18n::MAC_PROJECTS_ALL_PROJECTS).to_string(), None))
            .chain(
                self.lookup
                    .teams
                    .iter()
                    .map(|t| (t.key.clone(), Some(t.id))),
            );
        let pages: Vec<_> = pages.collect();
        pages
            .into_iter()
            .map(|(label, team)| {
                let (key, to) = match team {
                    Some(t) => (format!("proj-tab-{t}"), View::TeamProjects(t)),
                    None => ("proj-tab-all".to_string(), View::Projects),
                };
                let id = gpui::SharedString::from(key.clone());
                tab_button(id, label, here == team, cx)
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_view(to.clone(), window, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// Nothing to list: why, and the way to add the first project.
    pub(super) fn render_projects_empty(
        &mut self,
        filtering: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let add = empty_states::cta(
            "empty-add-project",
            i18n::t(i18n::MAC_PROJECTS_ADD_PROJECT),
            None,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.open_project_dialog(None, window, cx)
        }))
        .into_any_element();
        let team = self
            .view
            .team()
            .and_then(|t| self.lookup.team(t))
            .map(|t| t.name.clone());
        let (art, title, body) = match (filtering, team) {
            (true, _) => (
                empty_states::Art::Filter,
                i18n::t(i18n::MAC_PROJECTS_NO_PROJECTS_MATCH),
                i18n::t(i18n::MAC_PROJECTS_NO_PROJECT_STATUS).to_string(),
            ),
            (false, Some(team)) => (
                empty_states::Art::Box,
                i18n::t(i18n::MAC_PROJECTS_NO_PROJECTS_YET),
                format!(
                    "{team} has no projects. Add one, or add this team to an existing project."
                ),
            ),
            (false, None) => (
                empty_states::Art::Box,
                i18n::t(i18n::MAC_PROJECTS_NO_PROJECTS_YET),
                i18n::t(i18n::MAC_PROJECTS_PROJECTS_HINT).to_string(),
            ),
        };
        empty_states::empty_block(art, title, Some(body.into()), vec![add], false, cx)
    }
}
