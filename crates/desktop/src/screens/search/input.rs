//! Search header: input box, tabs, filter bar and keyboard handling (open, submit, escape).
//! Owns: `open_search`, `search_submit`, `search_escape`, `search_set_tab`, `render_search_header`, `render_search_tab`, `render_search_filter_bar`.
//! Depends on: `state`, `results`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Open the search page and focus the input.
    pub(crate) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != View::Search {
            self.search.back = Some(self.view.clone());
        }
        self.set_view(View::Search, window, cx);
        self.search.input.update(cx, |i, cx| i.set_text("", cx));
        self.search.hits.clear();
        self.search.sel = 0;
        self.search_want_comments();
        if self.search.recent.is_empty() {
            self.search.recent = load_recent();
        }
        focus_input(&self.search.input, window, cx);
        cx.notify();
    }

    fn search_set_tab(&mut self, tab: SearchTab, cx: &mut Context<Self>) {
        self.search.tab = tab;
        self.search_run(cx);
    }

    /// Open the highlighted hit (or the ID jump) on Enter.
    pub(crate) fn search_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(h) = self.search.hits.get(self.search.sel).copied() {
            self.search_open_hit(h, window, cx);
        } else {
            let q = self.search.input.read(cx).text().to_string();
            self.search_remember(&q);
            cx.notify();
        }
    }

    /// Esc clears the query, then leaves the page.
    pub(crate) fn search_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.input.read(cx).text().is_empty() {
            let back = self.search.back.take().unwrap_or(View::MyIssues);
            self.set_view(back, window, cx);
        } else {
            self.search.input.update(cx, |i, cx| i.set_text("", cx));
            self.search_run(cx);
        }
    }

    // ------------------------------------------------------------------ view
    fn render_search_tab(&self, tab: SearchTab, cx: &mut Context<Self>) -> AnyElement {
        let key = format!("search-tab-{}", tab as usize);
        tab_button(
            ("search-tab", tab as usize),
            tab.label(),
            self.search.tab == tab,
            cx,
        )
        .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.search_set_tab(tab, cx)))
        .into_any_element()
    }

    /// Input row plus tabs.
    pub(super) fn render_search_header(
        &mut self,
        has_query: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .h(px(metrics::BAR_H))
            .flex_none()
            .px(px(metrics::BAR_PAD + 4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .child(icon("search", 14., t.colors.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .child(self.search.input.clone()),
            )
            .when(has_query, |d| {
                d.child(
                    div()
                        .id("search-clear")
                        .pressable(i18n::t(i18n::MAC_SEARCH_CLEAR_SEARCH))
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe("search-clear".to_string()))
                        })
                        .size(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .hover_bg(t.colors.row_hover, t.radii.pill)
                        .tooltip_with_shortcut(i18n::t(i18n::MAC_SEARCH_CLEAR), Some("Esc"))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.search.input.update(cx, |i, cx| i.set_text("", cx));
                            this.search_run(cx);
                            focus_input(&this.search.input, window, cx);
                        }))
                        .child(icon("x", 16., t.colors.text_secondary)),
                )
            })
            .into_any_element()
    }

    /// The view bar of the page: what to search in, and the operators.
    pub(super) fn render_search_filter_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = ui::tab_row(cx).children(
            SearchTab::ALL
                .iter()
                .map(|tab| self.render_search_tab(*tab, cx)),
        );
        ui::view_bar()
            .child(tabs)
            .child(div().flex_1())
            .child(self.render_search_filter_button(cx))
            .into_any_element()
    }
}
