//! `Op::Insert`: check, authorize, write the row, then its effects.
//!
//! Owns: `insert`.
//! Must not: write before `authz::can_write` has passed.
use super::*;

impl Work<'_> {
    pub(super) async fn insert(
        &mut self,
        model: ModelKind,
        id: Uuid,
        fields: &Fields,
    ) -> Result<(), Reject> {
        // A reaction's id says who reacted to what with which emoji, so a second insert of it is
        // the same toggle made twice (two devices, an offline replay): accepted, changes nothing.
        // The same goes for putting a project in an initiative, and deleting an issue twice.
        let exists = self.tx.get(model, id).await?.is_some();
        let repeatable = matches!(
            model,
            ModelKind::Reaction
                | ModelKind::InitiativeProject
                | ModelKind::IssueTrash
                | ModelKind::IssueTriage
                | ModelKind::ProjectPlan
                | ModelKind::ProjectIcon
                | ModelKind::UserAvatar
                | ModelKind::UserBlock
                | ModelKind::InitiativePlan
                | ModelKind::TeamProfile
                | ModelKind::CycleArchive
                | ModelKind::ProjectDependency
                | ModelKind::DocumentSubscription
                | ModelKind::IssueSubscription
                | ModelKind::Favorite
        );
        if exists && !repeatable {
            return rej("already exists");
        }
        let mut f = fields.clone();
        f.insert("id".into(), Value::Id(id));
        // The time to purge is counted by the server's clock, not the deleting device's.
        if model == ModelKind::IssueTrash {
            f.insert("deleted_at".into(), Value::Int(self.ts));
        }
        // A creation time is the device's (work made offline keeps it), but no earlier than 1970
        // and no later than a day past the server's clock: charts walk from the earliest one.
        // Moved, never refused: an app that was offline must not lose what it made.
        if let Some(Value::Int(at)) = f.get_mut("created_at") {
            *at = (*at).clamp(0, self.ts + 86_400_000);
        }
        validate_fields(model, &f, true)?;
        match model {
            // Users, teams, the workspace and its role groups share one id space for sync
            // groups, so an id that already means one of them must not become another.
            ModelKind::Team => {
                let reserved = id == self.ws
                    || (ROLE_GUEST..=ROLE_OWNER).any(|r| id == role_group(self.ws, r))
                    || self.tx.get(ModelKind::User, id).await?.is_some();
                if reserved {
                    return rej("id is reserved");
                }
            }
            ModelKind::User => {
                if self.tx.get(ModelKind::Team, id).await?.is_some() {
                    return rej("id is reserved");
                }
            }
            ModelKind::Issue => {
                let team = f.get("team_id").and_then(Value::as_id).unwrap_or_default();
                if self.tx.get(ModelKind::Team, team).await?.is_none() {
                    return rej("unknown team");
                }
                let n = self.tx.next_number(team).await?;
                f.insert("number".into(), Value::Int(n));
            }
            ModelKind::Cycle => {
                let team = f.get("team_id").and_then(Value::as_id).unwrap_or_default();
                let n = self
                    .tx
                    .next_number(Uuid::new_v5(
                        &NS,
                        [team.as_bytes().as_slice(), b"cycle"].concat().as_slice(),
                    ))
                    .await?;
                f.insert("number".into(), Value::Int(n));
            }
            _ => {}
        }
        self.check_refs(model, &f, None, None).await?;
        self.check_template(model, &f).await?;
        let issue = f.get("issue_id").and_then(Value::as_id);
        let project = f.get("project_id").and_then(Value::as_id);
        let derived = match model {
            ModelKind::ProjectPlan => project.map(project_plan_id),
            ModelKind::ProjectIcon => project.map(project_icon_id),
            ModelKind::UserAvatar => f.get("user_id").and_then(Value::as_id).map(user_avatar_id),
            ModelKind::UserBlock => {
                let of = |field: &str| f.get(field).and_then(Value::as_id);
                of("user_id")
                    .zip(of("blocked_id"))
                    .map(|(user, blocked)| user_block_id(user, blocked))
            }
            ModelKind::InitiativePlan => f
                .get("initiative_id")
                .and_then(Value::as_id)
                .map(initiative_plan_id),
            ModelKind::ProjectDependency => {
                let blocker = f.get("blocker_id").and_then(Value::as_id);
                if blocker == project {
                    return rej("a project cannot block itself");
                }
                blocker
                    .zip(project)
                    .map(|(b, p)| project_dependency_id(b, p))
            }
            ModelKind::IssueTrash => issue.map(issue_trash_id),
            ModelKind::IssueTriage => issue.map(issue_triage_id),
            _ => Some(id),
        };
        if derived != Some(id) {
            return rej(format!(
                "the id of a {} row derives from its issue",
                model.name()
            ));
        }
        let groups = groups_for(model, self.ws, id, &f);
        let mut row = Row::new(model, id, f.clone());
        row.groups = groups.clone();
        authz::can_write(self.p, Kind::Insert, model, None, Some(&row), &[], &groups)?;
        // The apps delete an issue by putting it in the trash.
        if model == ModelKind::IssueTrash
            && let Some(issue) = row.id_field("issue_id")
            && let Some(issue) = self.tx.get(ModelKind::Issue, issue).await?
        {
            self.may_delete(&issue).await?;
        }
        if exists {
            return Ok(());
        }
        self.note_author(model, id).await?;
        let kept = self.kept_reactions(model, id, &f).await?;
        self.revive(model, id, &mut f, &groups).await?;
        row.fields.clone_from(&f);
        if model == ModelKind::Membership
            && let Some(u) = row.id_field("user_id")
        {
            self.touch_user(u).await?;
        }
        self.tx.put(row.clone()).await?;
        self.draft(model, id, Action::Insert, f, groups, vec![]);
        self.note_insert(&row).await?;
        self.mirror_written(&row).await?;
        self.document_row_added(&row).await?;
        self.duplicate_added(&row).await?;
        match model {
            ModelKind::Issue => {
                self.intake(&row).await?;
                self.join_current_cycle(id).await?;
                self.moves.inserted.push(row.clone());
                if let Some(a) = row.id_field("assignee_id") {
                    self.notify(a, NOTIF_ASSIGNED, Some(id)).await?;
                }
            }
            ModelKind::Reaction => self.notify_reaction(&row).await?,
            ModelKind::Comment => {
                self.restore_reactions(&row, kept).await?;
                if let Some(iid) = row.id_field("issue_id")
                    && let Some(Value::Bytes(body)) = row.fields.get("body")
                {
                    let mentioned = richtext::new_mentions(&[], body);
                    self.notify_mentions(&mentioned, Some(iid)).await?;
                }
                if let Some(iid) = row.id_field("issue_id")
                    && let Some(issue) = self.tx.get(ModelKind::Issue, iid).await?
                {
                    for u in self.audience(&issue).await? {
                        self.notify(u, NOTIF_COMMENT, Some(iid)).await?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
