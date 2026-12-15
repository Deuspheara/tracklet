//! Who made a row, and what that allows: a member deletes only what they created; admins and
//! owners delete anything. Also what an agent loses with the person who added it.
//!
//! Owns: `Work::{may_delete, note_author, limit_agents}`.
//! Must not: replace `authz::can_write`: these rules only narrow what it already allowed.
use super::*;

pub const NOT_YOURS: &str =
    "permission denied: only the person who created this, or an admin, can delete it";

/// Models that record their creator in a `creator_id` field.
fn names_its_creator(model: ModelKind) -> bool {
    matches!(
        model,
        ModelKind::Issue
            | ModelKind::Attachment
            | ModelKind::RecurringIssue
            | ModelKind::Document
            | ModelKind::Dashboard
    )
}

/// Shared objects with no creator field: the server remembers who made them.
fn creator_is_remembered(model: ModelKind) -> bool {
    matches!(
        model,
        ModelKind::Project
            | ModelKind::Label
            | ModelKind::Initiative
            | ModelKind::Milestone
            | ModelKind::Cycle
            | ModelKind::IssueTemplate
            | ModelKind::WorkflowState
    )
}

impl Work<'_> {
    /// Refuse removing `row` (deleting it, or whatever the apps call deleting) unless the actor
    /// made it or manages the workspace. A row whose maker is unknown is for admins.
    pub(super) async fn may_delete(&mut self, row: &Row) -> Result<(), Reject> {
        if self.p.system || self.p.role.is_some_and(|r| r >= ROLE_ADMIN) {
            return Ok(());
        }
        let creator = if names_its_creator(row.model) {
            row.id_field("creator_id")
        } else if creator_is_remembered(row.model) {
            self.tx.author(row.model, row.id).await?
        } else {
            return Ok(());
        };
        if creator == Some(self.p.user_id) {
            Ok(())
        } else {
            rej(NOT_YOURS)
        }
    }

    /// Remember who made a row that has no creator field. What the server writes by itself has
    /// no maker.
    pub(super) async fn note_author(&mut self, model: ModelKind, id: Uuid) -> Result<(), Reject> {
        if !self.p.system && creator_is_remembered(model) {
            self.tx.set_author(model, id, self.p.user_id).await?;
        }
        Ok(())
    }

    /// The person of `membership` leaves a team or the workspace: so do the agents they added,
    /// which never reach further than their creator.
    pub(super) async fn limit_agents(&mut self, membership: &Row) -> Result<(), Reject> {
        let Some(user) = membership.id_field("user_id") else {
            return Ok(());
        };
        let team = membership.id_field("team_id");
        for agent in self.tx.agents_of(user).await? {
            for held in self
                .tx
                .find(ModelKind::Membership, "user_id", agent)
                .await?
            {
                if team.is_none() || held.id_field("team_id") == team {
                    self.delete(ModelKind::Membership, held.id, false).await?;
                }
            }
        }
        Ok(())
    }

    /// `user` was given a lower role: no agent they added, or that such an agent added, keeps a
    /// higher one.
    pub(super) async fn cap_agents(&mut self, user: Uuid, role: i64) -> Result<(), Reject> {
        for agent in self.tx.agents_of(user).await? {
            for held in self
                .tx
                .find(ModelKind::Membership, "user_id", agent)
                .await?
            {
                if held.id_field("team_id").is_none() && held.int("role") > role {
                    let mut f = Fields::new();
                    f.insert("role".into(), Value::Int(role));
                    self.touch_user(agent).await?;
                    self.detach(&held, f).await?;
                }
            }
        }
        Ok(())
    }

    /// Someone removed from the workspace leaves its teams and projects too. The workspace
    /// membership itself is the one already being deleted.
    pub(super) async fn leave_everything(&mut self, user: Uuid) -> Result<(), Reject> {
        for model in [ModelKind::Membership, ModelKind::ProjectMember] {
            for row in self.tx.find(model, "user_id", user).await? {
                if model != ModelKind::Membership || row.id_field("team_id").is_some() {
                    self.delete(model, row.id, false).await?;
                }
            }
        }
        Ok(())
    }
}
