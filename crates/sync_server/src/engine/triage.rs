//! Intake: an issue an outsider, an agent or an integration files for a team with triage on waits
//! in that team's queue (`IssueTriage`); giving it a status takes it out.
//! Owns: `Work::intake`, `Work::leave_triage`. Entry points: `insert` and `update` of the
//! pipeline.
//! Not allowed: deciding what happens to a queued issue (people and apps do).
use super::{Reject, Work};
use model::*;
use protocol::Action;
use uuid::Uuid;

impl Work<'_> {
    /// Whether what the actor files for `team` should be looked at first: they are an agent, an
    /// integration, or not a member of it. Seeding, imports and moves by the server are not.
    async fn files_from_outside(&mut self, team: Uuid) -> Result<bool, Reject> {
        if self.p.system {
            return Ok(is_connector_actor(self.ws, self.p.user_id));
        }
        let user = self.tx.get(ModelKind::User, self.p.user_id).await?;
        let agent = user.is_some_and(|u| u.int("kind") == USER_AGENT);
        Ok(agent || !self.p.groups.contains(&team))
    }

    /// After `issue` was inserted.
    pub(super) async fn intake(&mut self, issue: &Row) -> Result<(), Reject> {
        let Some(team) = issue.id_field("team_id") else {
            return Ok(());
        };
        let rule = self
            .tx
            .get(ModelKind::TeamTriage, team_triage_id(team))
            .await?;
        let on = rule.is_some_and(|r| r.get("enabled") == Some(&Value::Bool(true)));
        if !on || !self.files_from_outside(team).await? {
            return Ok(());
        }
        let id = issue_triage_id(issue.id);
        if self.tx.get(ModelKind::IssueTriage, id).await?.is_some() {
            return Ok(());
        }
        let fields = IssueTriage {
            id,
            team_id: team,
            issue_id: issue.id,
            snoozed_until: None,
        }
        .to_fields();
        let mut row = Row::new(ModelKind::IssueTriage, id, fields.clone());
        row.groups.clone_from(&issue.groups);
        self.tx.put(row).await?;
        self.draft(
            ModelKind::IssueTriage,
            id,
            Action::Insert,
            fields,
            issue.groups.clone(),
            vec![],
        );
        Ok(())
    }

    /// Issue `id` was given a status: it no longer waits.
    pub(super) async fn leave_triage(&mut self, id: Uuid) -> Result<(), Reject> {
        self.not_its_own(id).await?;
        self.delete(ModelKind::IssueTriage, issue_triage_id(id), false)
            .await
    }
}
