//! Team list header: the view bar with the All-Active-Backlog tabs (the title lives in the
//! location bar) and the way to the team's saved views, over the filter bar.
//!
//! Owns: `render_list_header`, `render_saved_view_actions`.
//! Entry points: `render_list_header` (called by the root view).
//! Depends on: `filters` (`render_view_bar`, `render_filter_bar`), `ui::tab_button`.
use super::*;
use crate::i18n;

/// The header's tabs: element id, label and the status kinds they show (none: everything).
const TABS: [(&str, i18n::Msg, &[i64]); 3] = [
    ("tab-all", i18n::MAC_LISTS_ALL_ISSUES, &[]),
    ("tab-active", i18n::MAC_LISTS_ACTIVE, &[1, 2]),
    ("tab-backlog", i18n::MAC_LISTS_BACKLOG, &[0]),
];

impl Tracklet {
    /// The views page of the team this list belongs to (all views when it belongs to none).
    fn views_of_this_list(&self) -> View {
        let team = match self.view {
            View::Saved(id) => self.view_team(id),
            _ => self.view.team(),
        };
        team.map_or(View::Views, View::TeamViews)
    }

    /// The tab pills, their sliding fill and the saved-views button.
    fn render_list_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = ui::tab_row(cx);
        for (id, label, kinds) in TABS {
            let on = if kinds.is_empty() {
                self.filter.is_empty()
            } else {
                self.filter.only_kinds(kinds)
            };
            row = row.child(tab_button(id, i18n::t(label), on, cx).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.apply_filter(
                        |f, _| {
                            *f = Filter::default();
                            f.kinds = kinds.iter().copied().collect();
                        },
                        cx,
                    )
                },
            )));
        }
        row.child(
            ui::bar_button("team-views", "layers", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_SAVED_VIEWS), None)
                .child(ui::trigger_bounds("team-views"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    let to = this.views_of_this_list();
                    this.set_view(to, window, cx)
                })),
        )
        .into_any_element()
    }

    /// Header of every list-like view; issue views also get the filter bar.
    pub(crate) fn render_list_header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if matches!(self.view, View::Triage(_)) {
            return self.render_triage_bar(cx);
        }
        let is_issue_view = !matches!(self.view, View::Inbox | View::Projects | View::Cycles);
        let tabs = is_issue_view.then(|| self.render_list_tabs(cx));
        let top = self.render_view_bar(tabs, vec![], cx);
        let filter_bar = is_issue_view.then(|| self.render_filter_bar(cx)).flatten();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(top)
            .children(filter_bar)
            .into_any_element()
    }

    /// A saved view's own action in the location bar.
    pub(crate) fn render_saved_view_actions(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        vec![
            ui::bare_text_button(
                "fx-edit-view",
                i18n::t(i18n::MAC_LISTS_EDIT_VIEW),
                Some("pencil"),
                cx,
            )
            .child(ui::trigger_bounds("fx-edit-view"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_save_view_dialog(Some(id), cx)
            }))
            .into_any_element(),
        ]
    }
}
