//! Milestone picker: options for an issue's project and applying the choice.
//!
//! Owns: `Tracklet::milestone_picker_opts`, `apply_milestone_pick`.
//! Entry points: called from `picker.rs` (`open_picker_inner`, `apply_picker`) for `PickerKind::Milestone`.
//! Data helpers (`milestone_options`, `milestone_of_issue`, `set_issue_milestone`) live in
//! `screens/project_detail/data.rs`; every write is one undoable transaction.
use crate::app::{Opt, Tracklet};
use gpui::Context;
use model::Value;
use uuid::Uuid;

impl Tracklet {
    /// Options for `issue`'s project: "No milestone" then each milestone, the current one active.
    /// Empty when the issue has no project.
    pub(in crate::app) fn milestone_picker_opts(
        &self,
        issue: Uuid,
        project: Option<Uuid>,
    ) -> Vec<Opt> {
        let cur = self.milestone_of_issue(issue);
        self.milestone_options(project)
            .into_iter()
            .map(|(id, name)| Opt {
                label: name,
                value: id.map_or(Value::Null, Value::Id),
                kind: -1,
                color: None,
                active: id == cur,
                toggle: None,
            })
            .collect()
    }

    /// Link every target issue to the chosen milestone (`Null` clears it).
    pub(in crate::app) fn apply_milestone_pick(
        &mut self,
        targets: &[Uuid],
        value: &Value,
        cx: &mut Context<Self>,
    ) {
        for t in targets {
            self.set_issue_milestone(*t, value.as_id(), cx);
        }
    }
}
