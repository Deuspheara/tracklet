//! Copy and actions of the empty list states (team, saved view, project) per tab and filter.
//!
//! Owns: `render_list_empty`.
//! Entry points: `Tracklet::render_list_empty` (called by `team_list`).
//! Depends on: `block` (`empty_block`, `cta`), `ui::skeleton_rows` while hydrating.
use super::*;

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
            cta("empty-create", "Create issue", Some("C"), cx)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_create(None, window, cx)
                }))
                .into_any_element()
        };
        let is_issue_view = matches!(self.view, View::Team(_));
        if is_issue_view && self.filter.only_kinds(&[1, 2]) {
            let a = create(cx);
            return empty_block(
                Art::Issues,
                "Nothing in flight",
                Some("Issues in Todo or In Progress will appear here.".into()),
                vec![a],
                false,
                cx,
            );
        }
        if is_issue_view && self.filter.only_kinds(&[0]) {
            let a = create(cx);
            return empty_block(
                Art::Issues,
                "The backlog is empty",
                Some("Issues that are not planned yet will collect here.".into()),
                vec![a],
                false,
                cx,
            );
        }
        if !self.filter.is_empty() {
            let clear = secondary("empty-clear-filters", "Clear filters", cx)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_filters(cx)))
                .into_any_element();
            return empty_block(
                Art::Filter,
                "No issues match these filters",
                Some("Try removing a filter or widening your criteria.".into()),
                vec![clear],
                false,
                cx,
            );
        }
        let (title, body) = match self.view {
            View::Triage(_) => (
                "Nothing to triage",
                "Issues from agents, integrations and non-members wait here.",
            ),
            View::Project(_) => (
                "No issues in this project",
                "Add issues to this project to track progress toward its target.",
            ),
            View::Cycle(_) => (
                "No issues in this cycle",
                "Issues scheduled for this cycle will show up here.",
            ),
            View::Saved(_) => (
                "No issues in this view",
                "Nothing matches the saved filters right now.",
            ),
            _ => (
                "No issues yet",
                "Create an issue to start tracking work in this team.",
            ),
        };
        let a = create(cx);
        empty_block(Art::Issues, title, Some(body.into()), vec![a], false, cx)
    }
}
