//! Element-name resolution for the harness (`row-N`, `nav-*`, `chip-*`, ...) to window points.
//!
//! Owns: `target`. Not allowed: injecting input.
use crate::app::Tracklet;
use gpui::{Pixels, point, px};

/// Element names the harness can aim at:
/// `row-N` (Nth issue row of the current list), `nav-*` (sidebar items), `tab-<label>` (header
/// tabs), `create-btn` (sidebar compose button), `search-btn`, `card-C-K` / `col-C` (board), `inbox-row-N`,
/// `chip-status|priority|assignee|labels|more` (create modal), `fx-filter-btn`, `fx-display-btn`,
/// and anything else that records its bounds (the buttons of the page bars by their ids).
pub(super) fn target(t: &Tracklet, app: &gpui::App, name: &str) -> Option<gpui::Point<Pixels>> {
    let center = |b: gpui::Bounds<Pixels>| b.center();
    if let Some(n) = name.strip_prefix("row-") {
        let n: usize = n.parse().ok()?;
        let ix = t
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, crate::data::Item::Issue(_)))
            .nth(n)?
            .0;
        let b = t.list_state.bounds_for_item(ix)?;
        return Some(point(b.left() + px(300.), b.center().y));
    }
    let key = match name {
        "create-btn" => "new-issue",
        k => k,
    };
    // Probes, popover triggers and static anchors alike.
    ui::bounds_of(app, key).map(center)
}
