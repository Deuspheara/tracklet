//! What waits in triage is decided by a person: a key or app does not take what was filed for
//! its own account out of the queue, whichever way in it uses.
//!
//! Owns: `Work::check_waiting`, `Work::not_its_own`. Entry points: `apply` before each
//! operation, and `leave_triage` for a status the pipeline sets itself.
//! Must not: write anything.
use super::*;

impl Work<'_> {
    /// Refuse `op` if it would take a waiting issue of the caller's own out of the queue: close
    /// or move it, archive, delete or trash it, put it off, or turn the queue off.
    pub(super) async fn check_waiting(&mut self, op: &Op) -> Result<(), Reject> {
        if !self.by_key {
            return Ok(());
        }
        let (model, id) = op.target();
        match (model, op) {
            (ModelKind::Issue, Op::Archive { .. } | Op::Delete { .. }) => {
                self.not_its_own(id).await
            }
            (ModelKind::Issue, Op::Update { fields, .. }) => {
                let Some(old) = self.tx.get(model, id).await? else {
                    return Ok(());
                };
                let leaves = ["state_id", "team_id", "archived_at"].iter().any(|k| {
                    fields
                        .get(*k)
                        .is_some_and(|v| old.fields.get(*k) != Some(v))
                });
                if leaves {
                    self.not_its_own(id).await?;
                }
                Ok(())
            }
            (ModelKind::IssueTrash, Op::Insert { fields, .. }) => match fields.get("issue_id") {
                Some(Value::Id(issue)) => self.not_its_own(*issue).await,
                _ => Ok(()),
            },
            // Its mark in the queue: taken off, put off, or written over.
            (ModelKind::IssueTriage, _) => {
                let mark = self.tx.get(model, id).await?;
                match mark.and_then(|m| m.id_field("issue_id")) {
                    Some(issue) => self.not_its_own(issue).await,
                    None => Ok(()),
                }
            }
            // The queue itself: turned off, or gone with its team.
            (ModelKind::TeamTriage, Op::Update { .. } | Op::Delete { .. }) => {
                let rule = self.tx.get(model, id).await?;
                match rule.and_then(|r| r.id_field("team_id")) {
                    Some(team) => self.none_of_its_own_waits(team).await,
                    None => Ok(()),
                }
            }
            (ModelKind::Team, Op::Delete { .. }) => self.none_of_its_own_waits(id).await,
            _ => Ok(()),
        }
    }

    async fn none_of_its_own_waits(&mut self, team: Uuid) -> Result<(), Reject> {
        for mark in self
            .tx
            .find(ModelKind::IssueTriage, "team_id", team)
            .await?
        {
            if let Some(issue) = mark.id_field("issue_id") {
                self.not_its_own(issue).await?;
            }
        }
        Ok(())
    }

    /// Refused when `issue` waits in triage and was filed for the account the key acts for.
    pub(super) async fn not_its_own(&mut self, issue: Uuid) -> Result<(), Reject> {
        if !self.by_key {
            return Ok(());
        }
        let mark = issue_triage_id(issue);
        if self.tx.get(ModelKind::IssueTriage, mark).await?.is_none() {
            return Ok(());
        }
        let row = self.tx.get(ModelKind::Issue, issue).await?;
        if row.and_then(|r| r.id_field("creator_id")) == Some(self.p.user_id) {
            return rej(NOT_ITS_OWN);
        }
        Ok(())
    }
}
