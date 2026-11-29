//! A team may have issues join its current cycle when they are started or completed without
//! one (`CycleAutoAdd`).
//! Owns: `Work::join_current_cycle`. Entry points: the insert and status-change pipeline.
use super::{Reject, Work};
use model::*;
use protocol::Action;
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;

impl Work<'_> {
    /// Put issue `id` in its team's current cycle if its status calls for it.
    pub(super) async fn join_current_cycle(&mut self, id: Uuid) -> Result<(), Reject> {
        let Some(mut issue) = self.tx.get(ModelKind::Issue, id).await? else {
            return Ok(());
        };
        if issue.id_field("cycle_id").is_some() {
            return Ok(());
        }
        let Some(team) = issue.id_field("team_id") else {
            return Ok(());
        };
        let rule = self
            .tx
            .get(ModelKind::CycleAutoAdd, cycle_auto_add_id(team))
            .await?;
        let Some(rule) = rule else { return Ok(()) };
        let state = match issue.id_field("state_id") {
            Some(s) => self.tx.get(ModelKind::WorkflowState, s).await?,
            None => None,
        };
        let wanted = match state.map(|s| s.int("kind")) {
            Some(STATE_STARTED) => "started",
            Some(STATE_DONE) => "completed",
            _ => return Ok(()),
        };
        if rule.get(wanted) != Some(&Value::Bool(true)) {
            return Ok(());
        }
        let today = self.ts.div_euclid(DAY_MS);
        let cycles = self.tx.find(ModelKind::Cycle, "team_id", team).await?;
        let current = cycles
            .iter()
            .filter(|c| c.int("starts_at") <= today && today <= c.int("ends_at"))
            .min_by_key(|c| (c.int("starts_at"), c.id));
        let Some(cycle) = current.map(|c| c.id) else {
            return Ok(());
        };
        let value = Value::Id(cycle);
        issue.fields.insert("cycle_id".into(), value.clone());
        let groups = issue.groups.clone();
        self.tx.put(issue.clone()).await?;
        self.history(&issue, "cycle_id", Some(&Value::Null), Some(&value))
            .await?;
        self.draft(
            ModelKind::Issue,
            id,
            Action::Update,
            Fields::from([("cycle_id".to_string(), value)]),
            groups,
            vec![],
        );
        Ok(())
    }
}
