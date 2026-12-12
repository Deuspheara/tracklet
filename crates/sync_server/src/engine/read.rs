//! What a caller may read, and whether they may change one row.
//!
//! Owns: `principal`, `check_update`, `bootstrap`, `batch`, `range`.
//! Must not: answer rows outside the caller's groups.
use super::*;

impl Engine {
    /// Resolve the caller's principal (groups + role) from membership rows.
    pub async fn principal(&self, ctx: &AuthCtx) -> Result<Principal, EngineError> {
        let ms = self
            .store
            .by_index(
                ctx.workspace_id,
                ModelKind::Membership,
                "user_id",
                ctx.user_id,
            )
            .await?;
        Ok(principal_from(ctx, &ms))
    }

    /// May `ctx` change row `id`? Answers the row. A row the caller cannot see is "not found".
    pub async fn check_update(
        &self,
        ctx: &AuthCtx,
        model: ModelKind,
        id: Uuid,
    ) -> Result<Row, EngineError> {
        let p = self.principal(ctx).await?;
        let found = self.store.get(ctx.workspace_id, model, id).await?;
        let row = found
            .filter(|row| authz::can_read(&p, &row.groups))
            .ok_or_else(|| EngineError::BadRequest(format!("no such {}", model.name())))?;
        authz::can_write(
            &p,
            Kind::Update,
            model,
            Some(&row),
            Some(&row),
            &row.groups,
            &row.groups,
        )?;
        Ok(row)
    }

    /// Everything the principal may see, highest priority first, plus the sync_id it reflects.
    pub async fn bootstrap(
        &self,
        ctx: &AuthCtx,
    ) -> Result<(i64, Vec<Uuid>, Vec<Row>), EngineError> {
        let p = self.principal(ctx).await?;
        if p.role.is_none() && !ctx.system {
            return Err(Denied("not a member".into()).into());
        }
        let (sid, mut rows) = self.store.snapshot(ctx.workspace_id, &p.groups).await?;
        // Priority: structural data and the user's open assigned issues first, the rest after.
        let rank = |r: &Row| -> u8 {
            match r.model {
                ModelKind::Workspace
                | ModelKind::Team
                | ModelKind::User
                | ModelKind::Membership
                | ModelKind::WorkflowState => 0,
                ModelKind::Issue if r.id_field("assignee_id") == Some(ctx.user_id) => 1,
                ModelKind::Notification
                | ModelKind::View
                | ModelKind::Label
                | ModelKind::Project
                | ModelKind::Milestone
                | ModelKind::ProjectUpdate
                | ModelKind::ProjectMember
                | ModelKind::ProjectTeam
                | ModelKind::CycleRule
                | ModelKind::TeamEstimate
                | ModelKind::IssueTemplate
                | ModelKind::RecurringIssue
                | ModelKind::Initiative
                | ModelKind::InitiativeProject
                | ModelKind::InitiativeUpdate
                | ModelKind::InitiativePlan
                | ModelKind::Dashboard
                | ModelKind::TeamProfile
                | ModelKind::CycleArchive
                | ModelKind::NotificationState
                | ModelKind::Reminder
                | ModelKind::EmailPrefs
                | ModelKind::Document
                | ModelKind::DocumentSubscription
                | ModelKind::IssueSubscription
                | ModelKind::UserAvatar
                | ModelKind::ProjectIcon
                | ModelKind::UserBlock
                | ModelKind::SavedDraft
                | ModelKind::Favorite
                | ModelKind::CycleAutoAdd
                | ModelKind::CycleNote
                | ModelKind::Cycle => 2,
                ModelKind::Issue => 3,
                _ => 4,
            }
        };
        rows.sort_by_key(|r| (rank(r), r.model, r.id));
        Ok((sid, p.groups, rows))
    }

    /// Lazy-load: rows matching index keys, filtered by group.
    pub async fn batch(&self, ctx: &AuthCtx, req: &BatchRequest) -> Result<Vec<Row>, EngineError> {
        if req.keys.len() > 500 {
            return Err(EngineError::BadRequest("batch too large".into()));
        }
        let p = self.principal(ctx).await?;
        let mut out = BTreeMap::new();
        for k in &req.keys {
            let Some(fm) = meta(k.model).field(&k.index_key).filter(|f| f.indexed) else {
                return Err(EngineError::BadRequest(format!(
                    "`{}` is not an indexed field of {}",
                    k.index_key,
                    k.model.name()
                )));
            };
            for r in self
                .store
                .by_index(ctx.workspace_id, k.model, fm.name, k.value)
                .await?
            {
                if authz::can_read(&p, &r.groups) {
                    out.insert((r.model, r.id), r);
                }
            }
        }
        Ok(out.into_values().collect())
    }

    /// Filtered log range `(from, to]` for gap repair and catch-up.
    pub async fn range(
        &self,
        ctx: &AuthCtx,
        groups: &[Uuid],
        from: i64,
        to: i64,
    ) -> Result<Vec<Packet>, EngineError> {
        if to - from > 100_000 {
            return Err(EngineError::BadRequest("range too large".into()));
        }
        let min = self.store.min_retained(ctx.workspace_id).await?;
        if from < min {
            return Err(EngineError::BadRequest(
                "range no longer retained; bootstrap".into(),
            ));
        }
        let mut out = vec![];
        let mut cursor = from;
        while cursor < to {
            let acts = self
                .store
                .actions(ctx.workspace_id, cursor, to, 1000)
                .await?;
            let upto = if acts.len() == 1000 {
                acts.last().map_or(to, |a| a.sync_id)
            } else {
                to
            };
            let filtered = acts
                .into_iter()
                .filter(|a| a.groups.iter().any(|g| groups.contains(g)))
                .collect();
            out.push(Packet {
                from_sync_id: cursor,
                to_sync_id: upto,
                actions: filtered,
            });
            cursor = upto;
        }
        Ok(out)
    }
}
