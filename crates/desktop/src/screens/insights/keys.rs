//! Keyboard of the insights panel: gpui actions (bound in `keymap.default.json` under the
//! `Insights` and `InsightsTable` contexts) and their listeners.
//!
//! Owns: the `insights::*` actions, `wire_insights_toggle` (window root),
//! `wire_insights_panel`, `wire_insights_table`.
//! Depends on: `actions`.
use super::*;
use gpui::{Div, Stateful, actions};

actions!(
    insights,
    [
        ToggleInsights,
        CloseInsights,
        ChooseMeasure,
        ChooseSlice,
        ChooseSegment,
        SwitchTab,
        RowUp,
        RowDown,
        FirstRow,
        LastRow,
        ExpandRow,
        CollapseRow,
        ActivateRow
    ]
);

impl Tracklet {
    /// `⇧⌘I` anywhere in the window.
    pub(crate) fn wire_insights_toggle(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &ToggleInsights, window, cx| {
            this.toggle_insights(true, window, cx)
        }))
    }

    /// Keys that work wherever the focus is inside the panel.
    pub(super) fn wire_insights_panel(
        panel: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        panel
            .on_action(
                cx.listener(|this, _: &CloseInsights, window, cx| this.close_insights(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ChooseMeasure, _, cx| {
                this.choose_insights(Choice::Measure, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ChooseSlice, _, cx| this.choose_insights(Choice::Slice, cx)),
            )
            .on_action(cx.listener(|this, _: &ChooseSegment, _, cx| {
                this.choose_insights(Choice::Segment, cx)
            }))
            .on_action(cx.listener(|this, _: &SwitchTab, _, cx| {
                let next = match this.insights.tab {
                    InsightsTab::Breakdown => InsightsTab::Trend,
                    InsightsTab::Trend => InsightsTab::Breakdown,
                };
                this.set_insights_tab(next, cx)
            }))
    }

    /// Cursor keys of the table.
    pub(super) fn wire_insights_table(
        table: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        table
            .on_action(cx.listener(|this, _: &RowUp, _, cx| this.insights_move(-1, cx)))
            .on_action(cx.listener(|this, _: &RowDown, _, cx| this.insights_move(1, cx)))
            .on_action(cx.listener(|this, _: &FirstRow, _, cx| this.insights_edge(false, cx)))
            .on_action(cx.listener(|this, _: &LastRow, _, cx| this.insights_edge(true, cx)))
            .on_action(cx.listener(|this, _: &ExpandRow, _, cx| this.insights_expand(true, cx)))
            .on_action(cx.listener(|this, _: &CollapseRow, _, cx| this.insights_expand(false, cx)))
            .on_action(cx.listener(|this, _: &ActivateRow, _, cx| this.insights_activate(cx)))
    }
}
