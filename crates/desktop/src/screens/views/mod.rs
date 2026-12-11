//! Views page: the saved views of the workspace, a team and mine, to open, create, edit,
//! duplicate, delete and star.
//!
//! Owns: `render_views_page`, `new_view`. Rows are in `rows`; the row menu is the shell's entity
//! menu, the create / edit dialog is `filters::view_dialog`.
//! Entry points: `Tracklet::render_views_page` for `View::Views` and `View::TeamViews`.
//! Depends on: `app/actions/views.rs` (list and mutations).
mod rows;

use super::*;
use crate::i18n;

impl Tracklet {
    /// The page: scope tabs, then the views grouped by who can see them.
    pub(crate) fn render_views_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let team = self.view.team();
        let mut views = self.views_in_order();
        if let Some(team) = team {
            views.retain(|v| self.view_team(v.id) == Some(team));
        }
        let tabs = ui::tab_row(cx)
            .children(self.render_view_scope_tabs(cx))
            .into_any_element();
        let top = self.render_view_bar(Some(tabs), vec![], cx);
        let body = if views.is_empty() {
            self.render_views_empty(cx)
        } else {
            self.render_view_groups(views, cx)
        };
        div()
            .id("views-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(body)
            .into_any_element()
    }

    /// "All views" followed by a tab per team.
    fn render_view_scope_tabs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let here = self.view.team();
        let pages: Vec<_> = std::iter::once((i18n::t(i18n::MAC_LISTS_ALL_VIEWS).to_string(), None))
            .chain(
                self.lookup
                    .teams
                    .iter()
                    .map(|t| (t.key.clone(), Some(t.id))),
            )
            .collect();
        pages
            .into_iter()
            .map(|(label, team)| {
                let (key, to) = match team {
                    Some(t) => (format!("views-tab-{t}"), View::TeamViews(t)),
                    None => ("views-tab-all".to_string(), View::Views),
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

    fn render_views_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let add = empty_states::cta(
            "empty-new-view",
            i18n::t(i18n::MAC_LISTS_NEW_VIEW),
            None,
            cx,
        )
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe("empty-new-view".to_string()))
        })
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.new_view(cx)))
        .into_any_element();
        let team = self
            .view
            .team()
            .and_then(|t| self.lookup.team(t))
            .map(|t| t.name.clone());
        let title = match &team {
            Some(team) => i18n::fill(i18n::t(i18n::MAC_LISTS_NO_VIEWS_FOR), "team", team),
            None => i18n::t(i18n::MAC_LISTS_NO_VIEWS_YET).to_string(),
        };
        empty_states::empty_block(
            empty_states::Art::Filter,
            title,
            Some(
                "A view is a saved filter you can come back to: create one here, or filter a list \
                 and save it."
                    .into(),
            ),
            vec![add],
            false,
            cx,
        )
    }

    /// "New view": the name / visibility dialog. The view starts without filters (they are added
    /// on its page) and belongs to the team whose page this is.
    pub(crate) fn new_view(&mut self, cx: &mut Context<Self>) {
        self.filter = Filter::default();
        self.open_save_view_dialog(None, cx);
        if self.view.team().is_some() {
            self.proj.v_scope = ViewScope::Team;
        }
    }
    /// The page's action in the location bar.
    pub(crate) fn render_views_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            ui::bare_text_button(
                "new-view",
                i18n::t(i18n::MAC_LISTS_NEW_VIEW),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("new-view"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.new_view(cx)))
            .into_any_element(),
        ]
    }
}
