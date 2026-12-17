//! `Op::Delete`: cascades and detaches driven by metadata, then the effects of the delete.
//!
//! Owns: `delete`, `cascades`, `unreference`.
//! Must not: check permissions on cascaded rows: the caller was checked on the top row.
use super::*;

const HIDDEN_TEAM: &str = "permission denied: this is used by a team you are not in; \
     ask someone in that team, or join it first";

/// Whether deleting a `model` row also deletes the `k` rows that point at it through `field`;
/// otherwise the reference is taken off them.
fn cascades(model: ModelKind, k: ModelKind, field: &str) -> bool {
    (model == ModelKind::Issue
        && matches!(
            k,
            ModelKind::Comment
                | ModelKind::IssueHistory
                | ModelKind::Attachment
                | ModelKind::IssueRelation
                | ModelKind::IssueMilestone
                | ModelKind::Reaction
                | ModelKind::GitLink
                | ModelKind::ExternalLink
                | ModelKind::IssueWorkspace
                | ModelKind::IssueCheckpoint
                | ModelKind::IssueDescriptionVersion
                | ModelKind::IssueSubscription
                | ModelKind::IssueActivity
                | ModelKind::IssueTrash
                | ModelKind::IssueTriage
                | ModelKind::Reminder
        ))
        || (model == ModelKind::Comment && k == ModelKind::Reaction)
        || (model == ModelKind::Team
            && matches!(
                k,
                ModelKind::TeamEstimate
                    | ModelKind::IssueTemplate
                    | ModelKind::TeamAutomation
                    | ModelKind::TeamTriage
                    | ModelKind::TeamDisplay
                    | ModelKind::RecurringIssue
                    | ModelKind::Document
                    | ModelKind::CycleAutoAdd
                    | ModelKind::CycleNote
                    | ModelKind::CycleArchive
                    | ModelKind::Membership
            ))
        // A team's own profile goes with it; one that only sat under it
        // stands alone, keeping its copies.
        || (model == ModelKind::Team
            && k == ModelKind::TeamProfile
            && field == "team_id")
        || (model == ModelKind::Cycle
            && matches!(k, ModelKind::CycleNote | ModelKind::CycleArchive))
        || (model == ModelKind::Document
            && matches!(
                k,
                ModelKind::DocumentVersion
                    | ModelKind::DocumentComment
                    | ModelKind::DocumentSubscription
            ))
        || (model == ModelKind::Project
            && matches!(
                k,
                ModelKind::Milestone
                    | ModelKind::ProjectUpdate
                    | ModelKind::ProjectMember
                    | ModelKind::ProjectTeam
                    | ModelKind::InitiativeProject
                    | ModelKind::ProjectPlan
                    | ModelKind::ProjectIcon
                    | ModelKind::ProjectDependency
            ))
        || (model == ModelKind::Initiative
            && matches!(
                k,
                ModelKind::InitiativeProject | ModelKind::InitiativeUpdate
            ))
        // Its own plan goes with it; a plan that only sat under it moves to
        // the top level.
        || (model == ModelKind::Initiative
            && k == ModelKind::InitiativePlan
            && field == "initiative_id")
}

impl Work<'_> {
    pub(super) fn delete<'s>(
        &'s mut self,
        model: ModelKind,
        id: Uuid,
        top: bool,
    ) -> futures::future::BoxFuture<'s, Result<(), Reject>> {
        Box::pin(async move {
            let Some(old) = self.tx.get(model, id).await? else {
                return Ok(());
            };
            if top {
                authz::can_write(
                    self.p,
                    Kind::Delete,
                    model,
                    Some(&old),
                    None,
                    &old.groups,
                    &[],
                )?;
                // Moving an issue to another team deletes it here and writes it there.
                if !(model == ModelKind::Issue && self.moves.claim(&old)) {
                    self.may_delete(&old).await?;
                }
            }
            let mut old = old;
            self.before_delete(&mut old, top).await?;
            if model == ModelKind::Issue {
                self.return_borrowed(id).await?;
            }
            match model {
                ModelKind::Team
                    if !self
                        .tx
                        .find(ModelKind::Issue, "team_id", id)
                        .await?
                        .is_empty() =>
                {
                    return rej("team still has issues");
                }
                ModelKind::Membership => {
                    if let Some(u) = old.id_field("user_id") {
                        self.touch_user(u).await?;
                        if old.id_field("team_id").is_none() {
                            self.leave_everything(u).await?;
                        } else {
                            self.limit_agents(&old).await?;
                        }
                    }
                }
                _ => {}
            }
            // Cascades and detaches driven by metadata.
            for k in ModelKind::ALL {
                for fm in meta(*k)
                    .fields
                    .iter()
                    .filter(|f| f.reference == Some(model))
                {
                    let cascade = cascades(model, *k, fm.name);
                    let refs = self.tx.find(*k, fm.name, id).await?;
                    for r in refs {
                        if r.model == model && r.id == id {
                            continue;
                        }
                        if cascade {
                            self.delete(*k, r.id, false).await?;
                            continue;
                        }
                        self.unreference(model, id, *k, fm, &r).await?;
                    }
                }
            }
            self.bury(&old).await?;
            self.tx.remove(model, id).await?;
            self.draft(
                model,
                id,
                Action::Delete,
                Fields::new(),
                old.groups.clone(),
                vec![],
            );
            self.note_reminder(&old).await?;
            self.mirror_removed(&old).await?;
            if top {
                self.note_delete(&old).await?;
                self.duplicate_removed(&old).await?;
            }
            self.after_delete(&old, top).await
        })
    }

    /// Whether changing `r` would change the work of a team the actor is not in.
    fn in_a_team_not_yours(&self, r: &Row) -> bool {
        !self.p.system
            && matches!(
                r.model,
                ModelKind::Issue
                    | ModelKind::RecurringIssue
                    | ModelKind::IssueTemplate
                    | ModelKind::Document
            )
            && r.id_field("team_id")
                .is_some_and(|t| !self.p.groups.contains(&t))
    }

    /// Take the deleted row `id` of `model` off `r`, a row of kind `k` that points at it without
    /// being cascaded: clear an optional or listed reference, delete the user's own rows, else
    /// refuse.
    async fn unreference(
        &mut self,
        model: ModelKind,
        id: Uuid,
        k: ModelKind,
        fm: &FieldMeta,
        r: &Row,
    ) -> Result<(), Reject> {
        if self.in_a_team_not_yours(r) {
            return rej(HIDDEN_TEAM);
        }
        match fm.ty {
            FieldType::OptId | FieldType::Ids => {
                let mut f = Fields::new();
                if fm.ty == FieldType::OptId {
                    f.insert(fm.name.into(), Value::Null);
                } else {
                    f.insert(
                        fm.name.into(),
                        Value::Ids(
                            r.ids(fm.name)
                                .iter()
                                .copied()
                                .filter(|x| *x != id)
                                .collect(),
                        ),
                    );
                }
                self.detach(r, f).await?;
            }
            _ => {
                if matches!(
                    k,
                    ModelKind::Membership
                        | ModelKind::Notification
                        | ModelKind::ProjectMember
                        | ModelKind::NotificationState
                        | ModelKind::Reminder
                        | ModelKind::EmailPrefs
                        | ModelKind::DocumentSubscription
                        | ModelKind::IssueSubscription
                        | ModelKind::UserAvatar
                        | ModelKind::UserBlock
                        | ModelKind::SavedDraft
                        | ModelKind::Favorite
                        | ModelKind::Reaction
                ) && model == ModelKind::User
                {
                    self.delete(k, r.id, false).await?;
                } else {
                    return rej(format!(
                        "{} is still referenced by {}",
                        model.name(),
                        k.name()
                    ));
                }
            }
        }
        Ok(())
    }
}
