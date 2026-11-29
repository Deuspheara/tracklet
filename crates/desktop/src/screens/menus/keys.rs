//! Issue-feature keyboard actions (due date, estimate, relations, sub-issue, duplicate, delete, subscribe, copy id).
//!
//! Owns: the `issue::*` action structs and `Tracklet::wire_issue_feature_actions` (called from `root_view`).
//! Entry points: `wire_issue_feature_actions`. Bindings live in `keymap.default.json` (contexts
//! `IssueList` and `IssueDetail && !TextInput`).
//! Depends on: `app::actions` (`open_picker`, `run_issue_cmd`, `copy_issue_field`).
use super::*;
use crate::app::IssueCmd;
use gpui::{Div, Stateful, actions};

actions!(
    issue,
    [
        PickDue,
        PickEstimate,
        AddRelation,
        AddReaction,
        AddSubIssue,
        DuplicateIssue,
        DeleteIssue,
        ToggleSubscribe,
        CopyIssueId,
        OpenIssueMenu,
        DateLeft,
        DateRight,
        DatePrevMonth,
        DateNextMonth
    ]
);

impl Tracklet {
    /// Wire the `issue::*` actions on the root element.
    pub(crate) fn wire_issue_feature_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let root = Self::wire_board_actions(root, cx);
        root.on_action(cx.listener(|this, _: &PickDue, window, cx| {
            this.open_picker(PickerKind::Due, window, cx)
        }))
        .on_action(cx.listener(|this, _: &PickEstimate, window, cx| {
            this.open_picker(PickerKind::Estimate, window, cx)
        }))
        .on_action(cx.listener(|this, _: &AddRelation, window, cx| {
            this.open_picker(PickerKind::RelationType, window, cx)
        }))
        .on_action(cx.listener(|this, _: &AddReaction, window, cx| {
            this.open_reaction_picker(None, crate::app::ISSUE_REACTION_ANCHOR, window, cx)
        }))
        .on_action(cx.listener(|this, _: &AddSubIssue, window, cx| {
            this.run_issue_cmd(IssueCmd::AddSubIssue, window, cx)
        }))
        .on_action(cx.listener(|this, _: &DuplicateIssue, window, cx| {
            this.run_issue_cmd(IssueCmd::Duplicate, window, cx)
        }))
        .on_action(cx.listener(|this, _: &DeleteIssue, window, cx| {
            // The initiative pages delete the row under their own cursor.
            if matches!(this.view, View::Initiatives | View::Initiative(_)) {
                return this.delete_at_initiative_cursor(cx);
            }
            this.run_issue_cmd(IssueCmd::Delete, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ToggleSubscribe, window, cx| {
            this.run_issue_cmd(IssueCmd::Subscribe, window, cx)
        }))
        .on_action(cx.listener(|this, _: &CopyIssueId, window, cx| {
            this.run_issue_cmd(IssueCmd::Copy(CopyField::Id), window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &OpenIssueMenu, window, cx| this.open_issue_menu(window, cx)),
        )
    }

    /// Open the issue actions menu for the open issue (anchored under the top bar's `...`) or the cursor row.
    pub(crate) fn open_issue_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self
            .detail
            .as_ref()
            .map(|d| d.id)
            .or_else(|| self.current_id())
        else {
            return;
        };
        let at = ui::anchor_of(cx, "issue-more")
            .map(|b| gpui::point(b.left(), b.bottom() + px(4.)))
            .unwrap_or_else(|| gpui::point(px(520.), px(100.)));
        self.open_context_menu(id, at, window, cx);
    }
}
