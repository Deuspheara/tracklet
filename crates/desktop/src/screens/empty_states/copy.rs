//! Copy and actions of the empty list states (team, saved view, project) per tab and filter.
//!
//! Owns: `render_list_empty`.
//! Entry points: `Tracklet::render_list_empty` (called by `team_list`).
//! Depends on: `block` (`empty_block`, `cta`), `ui::skeleton_rows` while hydrating.
use super::*;
use crate::i18n;

/// Placeholder rows shown while the first sync fills an empty local store.
const HYDRATE_ROWS: usize = 8;

impl Tracklet {
    /// True while this device has no issues at all and is still fetching them.
    fn hydrating(&self) -> bool {
        use sync_client::Conn;
        matches!(self.status.conn, Some(Conn::Handshaking | Conn::CatchingUp))
            && self.sync.read(|c| c.pool.len(ModelKind::Issue) == 0)
    }

    /// The empty team / saved-view / project list: which state it is depends on the tab and filters.
    pub(crate) fn render_list_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // Nothing local yet and the first sync is still running: placeholders, not "empty".
        if self.hydrating() {
            return ui::skeleton_rows(HYDRATE_ROWS, cx).into_any_element();
        }
        let create = |cx: &mut Context<Self>| {
            cta(
                "empty-create",
                i18n::t(i18n::MAC_EMPTY_CREATE_ISSUE),
                Some("C"),
                cx,
            )
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.open_create(None, window, cx)),
            )
            .into_any_element()
        };
        let is_issue_view = matches!(self.view, View::Team(_));
        if is_issue_view && self.filter.only_kinds(&[1, 2]) {
            let a = create(cx);
            return empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_EMPTY_NOTHING_IN_FLIGHT),
                Some(i18n::t(i18n::MAC_EMPTY_IN_FLIGHT_HINT).into()),
                vec![a],
                false,
                cx,
            );
        }
        if is_issue_view && self.filter.only_kinds(&[0]) {
            let a = create(cx);
            return empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_EMPTY_THE_BACKLOG_IS_EMPTY),
                Some(i18n::t(i18n::MAC_EMPTY_BACKLOG_HINT).into()),
                vec![a],
                false,
                cx,
            );
        }
        if !self.filter.is_empty() {
            let clear = secondary(
                "empty-clear-filters",
                i18n::t(i18n::MAC_EMPTY_CLEAR_FILTERS),
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_filters(cx)))
            .into_any_element();
            return empty_block(
                Art::Filter,
                i18n::t(i18n::MAC_EMPTY_NO_MATCH),
                Some(i18n::t(i18n::MAC_EMPTY_WIDEN_HINT).into()),
                vec![clear],
                false,
                cx,
            );
        }
        let (title, body) = match self.view {
            View::Triage(_) => (
                i18n::t(i18n::MAC_EMPTY_NOTHING_TO_TRIAGE),
                i18n::t(i18n::MAC_EMPTY_TRIAGE_HINT),
            ),
            View::Project(_) => (
                i18n::t(i18n::MAC_EMPTY_NO_ISSUES_IN_THIS_PROJECT),
                i18n::t(i18n::MAC_EMPTY_PROJECT_HINT),
            ),
            View::Cycle(_) => (
                i18n::t(i18n::MAC_EMPTY_NO_ISSUES_IN_THIS_CYCLE),
                i18n::t(i18n::MAC_EMPTY_CYCLE_HINT),
            ),
            View::Saved(_) => (
                i18n::t(i18n::MAC_EMPTY_NO_ISSUES_IN_THIS_VIEW),
                i18n::t(i18n::MAC_EMPTY_VIEW_HINT),
            ),
            _ => (
                i18n::t(i18n::MAC_EMPTY_NO_ISSUES_YET),
                i18n::t(i18n::MAC_EMPTY_TEAM_HINT),
            ),
        };
        let a = create(cx);
        empty_block(Art::Issues, title, Some(body.into()), vec![a], false, cx)
    }
}
