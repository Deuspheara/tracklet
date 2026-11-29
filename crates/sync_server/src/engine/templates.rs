//! Cross-row rules of an issue template: what it names must exist where it will be used.
//! Owns: `Work::check_template`. Entry points: called by `insert` and `update`, after the
//! generic reference checks (`integrity.rs`).
//! Not allowed: writing rows. Role checks live in `authz`.
use super::{Reject, Work, rej};
use model::*;

impl Work<'_> {
    /// A template's status and team labels belong to its team; a workspace template (used by
    /// every team) can name neither.
    pub(super) async fn check_template(
        &mut self,
        model: ModelKind,
        fields: &Fields,
    ) -> Result<(), Reject> {
        if model != ModelKind::IssueTemplate {
            return Ok(());
        }
        let team = fields.get("team_id").and_then(Value::as_id);
        if let Some(state) = fields.get("state_id").and_then(Value::as_id) {
            let row = self.tx.get(ModelKind::WorkflowState, state).await?;
            if team.is_none() || row.is_none_or(|r| r.id_field("team_id") != team) {
                return rej("the template's status belongs to a different team");
            }
        }
        for label in fields
            .get("label_ids")
            .and_then(Value::as_ids)
            .unwrap_or_default()
        {
            let row = self.tx.get(ModelKind::Label, *label).await?;
            if row
                .and_then(|r| r.id_field("team_id"))
                .is_some_and(|t| Some(t) != team)
            {
                return rej("a template label belongs to a different team");
            }
        }
        Ok(())
    }
}
