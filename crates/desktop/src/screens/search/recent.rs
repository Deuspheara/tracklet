//! Recent searches: in-memory list, on-disk persistence and the recent block.
//! Owns: `render_search_recent`, `search_remember`, `load_recent`, `save_recent`.
//! Depends on: `state::SearchUi`.
use super::*;
use crate::i18n;

const MAX_RECENT: usize = 10;

impl Tracklet {
    /// Push a query to the recent list and persist it.
    pub(super) fn search_remember(&mut self, q: &str) {
        let q = q.trim();
        if q.is_empty() {
            return;
        }
        self.search.recent.retain(|r| r != q);
        self.search.recent.insert(0, q.to_string());
        self.search.recent.truncate(MAX_RECENT);
        save_recent(&self.search.recent);
    }

    /// Recent searches block.
    pub(super) fn render_search_recent(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        if self.search.recent.is_empty() {
            return empty_block(
                Art::Search,
                i18n::t(i18n::MAC_SEARCH_SEARCH_EVERYTHING),
                Some(i18n::t(i18n::MAC_SEARCH_FIND_HINT).into()),
                vec![],
                false,
                cx,
            );
        }
        let rows = self.search.recent.iter().enumerate().map(|(i, q)| {
            let q2 = q.clone();
            div()
                .id(("recent", i))
                .pressable(q.clone())
                .h(px(32.))
                .px(px(24.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(t.radii.md)
                .cursor_pointer()
                .text_size(t.text.body)
                .text_color(t.colors.text_secondary)
                .hover(|d| d.text_color(t.colors.text))
                .hover_bg(t.colors.row_hover, t.radii.md)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.search
                        .input
                        .update(cx, |inp, cx| inp.set_text(&q2, cx));
                    this.search_run(cx);
                    focus_input(&this.search.input, window, cx);
                }))
                .child(icon("search", 14., t.colors.text_tertiary))
                .child(q.clone())
                .into_any_element()
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .pt(px(8.))
            .child(
                div()
                    .h(px(28.))
                    .px(px(32.))
                    .flex()
                    .items_center()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_SEARCH_RECENT_SEARCHES)),
            )
            .children(rows)
            .child(
                div()
                    .id("search-clear-history")
                    .pressable(i18n::t(i18n::MAC_SEARCH_CLEAR_SEARCH_HISTORY))
                    .h(px(32.))
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .hover(|d| d.text_color(t.colors.text_secondary))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.search.recent.clear();
                        save_recent(&[]);
                        cx.notify();
                    }))
                    .child(icon("x", 14., t.colors.text_tertiary))
                    .child(i18n::t(i18n::MAC_SEARCH_CLEAR_HISTORY)),
            )
            .into_any_element()
    }
}

// ------------------------------------------------------------------------------------ recents
fn recent_path() -> Option<std::path::PathBuf> {
    crate::services::paths::config_root().map(|d| d.join("recent_searches.json"))
}

/// Read recent searches from disk.
pub(super) fn load_recent() -> Vec<String> {
    recent_path()
        .and_then(|p| crate::platform::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .map(|mut v| {
            v.truncate(MAX_RECENT);
            v
        })
        .unwrap_or_default()
}

fn save_recent(v: &[String]) {
    if crate::frames::manual() {
        return;
    }
    if let Some(p) = recent_path() {
        if let Some(d) = p.parent() {
            let _ = crate::platform::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string(v) {
            let _ = crate::platform::fs::write(p, s);
        }
    }
}
