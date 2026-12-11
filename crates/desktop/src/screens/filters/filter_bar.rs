//! The filter bar under the view bar, there only while something filters the list, and the
//! "hidden by filters" footer.
//!
//! Owns: `render_filter_bar`, `render_hidden_footer`. On a saved view the bar shows the view's own
//! chips first, then ad-hoc ones after a divider, with `Revert` / `Save changes` when they differ.
//! Entry points: both are called by the list/board/cycle screens.
//! Depends on: `super::chips`.
use super::groups;
use super::*;
use crate::i18n;

impl Tracklet {
    /// The chips and what to do with them; `None` while there is nothing to show.
    pub(crate) fn render_filter_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx);
        // The Active / Backlog tabs of the list header own their preset: no chips for it.
        let tabs = matches!(self.view, View::Team(_) | View::Board(_) | View::Saved(_));
        let preset = tabs && (self.filter.only_kinds(&[1, 2]) || self.filter.only_kinds(&[0]));
        let clauses = if preset {
            Vec::new()
        } else {
            self.filter.all_clauses()
        };
        let base = self.view_clauses();
        let page = self.filter.clone();
        let held = self.fx.saved.as_ref().map(|s| s.filter.clone());
        let grouped = page.groups.iter().any(|g| !g.is_empty())
            || held.as_ref().is_some_and(|f| !f.groups.is_empty());
        let active = !clauses.is_empty() || !base.is_empty() || grouped;
        let saved_view = match &self.view {
            View::Saved(id) => Some(*id),
            _ => None,
        };
        let unsaved = self.view_has_unsaved();
        let can_save = saved_view.is_some_and(|id| self.can_edit_view(id));
        // "Match all / any" edits the ad-hoc group when it has a choice to make, else the view's.
        let parts = clauses.len() + page.groups.len();
        let match_view = parts < 2 && base.len() > 1;
        let any = match &self.fx.saved {
            Some(s) if match_view => s.filter.any,
            _ => self.filter.any,
        };
        // The view's chips and groups come first, numbered before the page's.
        let plain = held.as_ref().map_or(0, |f| f.all_clauses().len());
        let mut chips: Vec<AnyElement> = base
            .iter()
            .take(plain)
            .enumerate()
            .map(|(i, c)| self.render_filter_chip(i, c, cx))
            .collect();
        if let Some(f) = &held {
            let mut next = plain;
            chips.extend(self.render_filter_groups(groups::Owner::View, f, &mut next, cx));
        }
        if !base.is_empty() && !clauses.is_empty() {
            chips.push(
                div()
                    .w(px(1.))
                    .h(px(16.))
                    .flex_none()
                    .bg(t.colors.border_strong)
                    .into_any_element(),
            );
        }
        for (i, c) in clauses.iter().enumerate() {
            chips.push(self.render_filter_chip(base.len() + i, c, cx));
        }
        let mut next = base.len() + page.all_clauses().len();
        chips.extend(self.render_filter_groups(groups::Owner::Page, &page, &mut next, cx));
        let matching = parts > 1 || match_view;
        if chips.is_empty() && !unsaved && !matching {
            return None;
        }
        // The actions sit at the right end; in a narrow window they take a line of their own.
        let actions = div()
            .ml_auto()
            .flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap(px(8.))
            .when(matching, |d| {
                d.child(
                    div()
                        .id("fx-match")
                        .pressable(if any {
                            i18n::t(i18n::MAC_LISTS_MATCH_ANY_FILTER)
                        } else {
                            i18n::t(i18n::MAC_LISTS_MATCH_ALL_FILTERS)
                        })
                        .h(px(24.))
                        .px(px(8.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .rounded_full()
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text_secondary)
                        .cursor_pointer()
                        .hover_bg(t.colors.row_hover, t.radii.pill)
                        .child(if any {
                            i18n::t(i18n::MAC_LISTS_MATCH_ANY_FILTER)
                        } else {
                            i18n::t(i18n::MAC_LISTS_MATCH_ALL_FILTERS)
                        })
                        .child(icon("chevron-down", 12., t.colors.text_tertiary))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if match_view {
                                this.toggle_view_match(cx)
                            } else {
                                this.edit_filter(|f| f.any = !f.any, cx)
                            }
                        })),
                )
            })
            .when(unsaved, |d| {
                d.child(
                    div()
                        .id("fx-unsaved")
                        .h(px(24.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(div().size(px(6.)).rounded_full().bg(t.colors.warn))
                        .child(i18n::t(i18n::MAC_LISTS_UNSAVED_CHANGES)),
                )
                .child(
                    self.render_bar_button("fx-revert", i18n::t(i18n::MAC_LISTS_REVERT), false, cx)
                        .text_color(t.colors.text_secondary)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.revert_view_changes(cx)),
                        ),
                )
                .when(can_save, |d| {
                    d.child(
                        self.render_bar_button(
                            "fx-save-changes",
                            i18n::t(i18n::MAC_LISTS_SAVE_CHANGES),
                            true,
                            cx,
                        )
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.save_view_changes(cx)),
                        ),
                    )
                })
            })
            .when(active && saved_view.is_none(), |d| {
                d.child(
                    self.render_bar_button("fx-clear", i18n::t(i18n::MAC_LISTS_CLEAR), false, cx)
                        .text_color(t.colors.text_secondary)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.clear_filters(cx)),
                        ),
                )
                // "My issues" is not something a view can store: it would list everyone's.
                .when(self.view != View::MyIssues, |d| {
                    d.child(
                        self.render_bar_button("fx-save", i18n::t(i18n::MAC_LISTS_SAVE), true, cx)
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.save_view(cx)),
                            ),
                    )
                })
            });
        let bar = div()
            .min_h(px(39.))
            .flex_none()
            .w_full()
            .px(px(metrics::BAR_PAD + 4.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("filter-bar".into()))
            })
            .children(chips)
            .child(actions);
        Some(bar.into_any_element())
    }

    /// `2 issues hidden by filters   Clear Filters x` under the list.
    pub(crate) fn render_hidden_footer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx);
        let n = self.fx.hidden;
        if n == 0 || self.filter.is_empty() {
            return None;
        }
        Some(
            div()
                .h(px(40.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(
                    div().child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(
                                div()
                                    .font_weight(FontWeight(600.))
                                    .text_color(t.colors.text_secondary)
                                    .child(format!(
                                        "{n} {}",
                                        i18n::t(if n == 1 {
                                            i18n::MAC_LISTS_ISSUE_ONE
                                        } else {
                                            i18n::MAC_LISTS_ISSUE_MANY
                                        })
                                    )),
                            )
                            .child(i18n::t(i18n::MAC_LISTS_HIDDEN_BY_FILTERS)),
                    ),
                )
                .child(
                    div()
                        .id("fx-clear-footer")
                        .pressable(i18n::t(i18n::MAC_LISTS_CLEAR_FILTERS))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .cursor_pointer()
                        .text_color(t.colors.text_secondary)
                        .hover(|d| d.text_color(t.colors.text))
                        .child(i18n::t(i18n::MAC_LISTS_CLEAR_FILTERS2))
                        .child(icon("x", 12., t.colors.text_tertiary))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.clear_filters(cx)),
                        ),
                )
                .into_any_element(),
        )
    }
}
