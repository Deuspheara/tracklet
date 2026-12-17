//! The "Filter" button of the search page: a menu that adds a query operator (`assignee:me`,
//! `status:started`, ...) to the input, or removes it again.
//! Owns: `render_search_filter_button`. State: `SearchUi::filter_menu`.
//! Entry points: called from `render_search_filter_bar`.
use super::*;
use crate::i18n;

/// Bounds key of the button the menu hangs from.
const BUTTON: &str = "search-filter-btn";

/// `(operator, label, icon)` of every entry.
const OPERATORS: [(&str, i18n::Msg, &str); 7] = [
    (
        "assignee:me",
        i18n::MAC_SEARCH_ASSIGNED_ME,
        "circle-user-round",
    ),
    (
        "assignee:none",
        i18n::MAC_SEARCH_UNASSIGNED,
        "circle-user-round",
    ),
    (
        "status:started",
        i18n::MAC_SEARCH_IN_PROGRESS,
        "status-progress",
    ),
    ("status:unstarted", i18n::MAC_SEARCH_TODO, "circle-dot"),
    ("status:done", i18n::MAC_SEARCH_DONE, "circle-check"),
    (
        "priority:urgent",
        i18n::MAC_SEARCH_URGENT,
        "priority-medium",
    ),
    ("priority:high", i18n::MAC_SEARCH_HIGH, "priority-medium"),
];

/// `query` with `op` added, replacing another value of the same operator; without it when it was
/// already there.
pub(super) fn toggle_operator(query: &str, op: &str) -> String {
    let key = op.split_once(':').map_or(op, |p| p.0);
    let had = query.split_whitespace().any(|w| w.eq_ignore_ascii_case(op));
    let mut words: Vec<&str> = query
        .split_whitespace()
        .filter(|w| {
            w.split_once(':')
                .is_none_or(|(k, _)| !k.eq_ignore_ascii_case(key))
        })
        .collect();
    if !had {
        words.push(op);
    }
    words.join(" ")
}

impl Tracklet {
    /// The button, and its menu while open.
    pub(super) fn render_search_filter_button(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let button = ui::bar_button(BUTTON, "list-filter", self.search.filter_menu, cx)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_SEARCH_SEARCH_FILTERS), None)
            .child(ui::trigger_bounds(BUTTON))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.search.filter_menu = !this.search.filter_menu;
                cx.notify();
            }));
        div()
            .flex_none()
            .child(button)
            .children(shared::popover::leaving(
                self,
                cx,
                "search-filter-menu",
                |t| t.search.filter_menu,
                |t, v| t.search.filter_menu = v,
                |t, cx| t.render_search_filter_menu(cx),
            ))
            .into_any_element()
    }

    fn render_search_filter_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.search.filter_menu {
            return None;
        }
        let anchor = shared::popover::trigger(cx, BUTTON)?;
        let t = theme(cx);
        let query = self.search.input.read(cx).text().to_string();
        let items: Vec<ui::NavItem> = OPERATORS
            .into_iter()
            .map(|(op, label, glyph)| {
                let on = query.split_whitespace().any(|w| w.eq_ignore_ascii_case(op));
                let label = i18n::t(label);
                let row = ui::menu_row(op, false, cx)
                    .child(icon(glyph, 14., t.colors.text_tertiary))
                    .child(div().flex_1().child(label))
                    .when(on, |d| d.child(icon("check", 14., t.colors.text_secondary)))
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(op.to_string())));
                let run = shared::popover::dismiss_with(cx, move |this, window, cx| {
                    this.search.filter_menu = false;
                    let q = toggle_operator(this.search.input.read(cx).text(), op);
                    this.search.input.update(cx, |i, cx| i.set_text(&q, cx));
                    this.search_run(cx);
                    focus_input(&this.search.input, window, cx);
                });
                ui::NavItem::new(row, run).checked(on).label(label)
            })
            .collect();
        Some(
            ui::nav_menu(
                "search-filter-menu",
                i18n::t(i18n::MAC_SEARCH_SEARCH_FILTERS),
                anchor,
                popover_shell(220., cx),
            )
            .items(items)
            .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                this.search.filter_menu = false;
                cx.notify();
            }))
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_operator_adds_replaces_and_removes() {
        assert_eq!(
            toggle_operator("login bug", "assignee:me"),
            "login bug assignee:me"
        );
        assert_eq!(
            toggle_operator("bug status:done", "status:started"),
            "bug status:started"
        );
        assert_eq!(toggle_operator("bug assignee:me", "assignee:me"), "bug");
    }
}
