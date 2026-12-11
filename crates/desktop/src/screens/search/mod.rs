//! Global search page: instant local full-text search over issues, projects and documents.
//! Owns: `render_search` and the `OpenSearch` gpui action.
//! Entry points: `Tracklet::render_search`, `Tracklet::open_search`.
//! Depends on: `state::SearchUi`, `query_parser`, `results`, `recent`, `input`.
mod filter_menu;
mod input;
mod query_parser;
mod recent;
mod results;
mod state;
#[cfg(test)]
mod tests;

use super::*;
use crate::i18n;
use crate::screens::empty_states::{Art, empty_block};
use gpui::{Entity, actions};
pub(crate) use query_parser::parse_query;
use query_parser::{MAX_HITS, id_query, op_matches};
use recent::load_recent;
pub use state::{Hit, SearchTab, SearchUi};
use sync_client::LocalStore as _;
use ui::input::{TextInput, TextInputEvent};

actions!(tracklet, [OpenSearch]);

impl Tracklet {
    /// Search page: header, results or recent searches.
    pub(crate) fn render_search(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let q = self.search.input.read(cx).text().trim().to_string();
        let body: AnyElement = if q.is_empty() {
            self.render_search_recent(cx)
        } else if self.search.hits.is_empty() {
            let docs = self.search.tab == SearchTab::Documents;
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .pb(px(40.))
                .text_size(px(14.))
                .text_color(t.colors.text_secondary)
                .child(if docs {
                    i18n::fill(i18n::t(i18n::MAC_SEARCH_NO_DOCUMENTS), "q", &q)
                } else {
                    i18n::fill(i18n::t(i18n::MAC_SEARCH_NO_RESULTS), "q", &q)
                })
                .into_any_element()
        } else {
            let rows: Vec<AnyElement> = self
                .search
                .hits
                .clone()
                .into_iter()
                .enumerate()
                .map(|(i, h)| self.render_search_row(i, h, cx))
                .collect();
            div()
                .id("search-results")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(rows)
                .with_scrollbar()
                .into_any_element()
        };
        div()
            .key_context("Search")
            .on_action(cx.listener(|this, _: &ui::input::Down, _, cx| this.search_move(1, cx)))
            .on_action(cx.listener(|this, _: &ui::input::Up, _, cx| this.search_move(-1, cx)))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.render_search_header(!q.is_empty(), cx))
            .child(self.render_search_filter_bar(cx))
            .child(ui::motion::swap(
                "search-tab",
                self.search.tab as u8,
                ui::motion::Enter::soft(),
                div().flex_1().min_h_0().flex().flex_col().child(body),
            ))
            .into_any_element()
    }
}
