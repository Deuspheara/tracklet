//! What every operation of a transaction uses: drafts, derived ids, history, covering.
//!
//! Owns: `draft`, `derived_id`, `touch_user`, `history`, `apply` (one op), `detach`, `finish_covering`.
//! Must not: authorize: each operation asks `authz` itself.
use super::*;

fn history_text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Null => None,
        Value::Bool(b) => Some(b.to_string()),
        Value::Int(i) => Some(i.to_string()),
        Value::Str(s) => Some(s.clone()),
        Value::Id(i) => Some(i.to_string()),
        Value::Ids(v) => Some(
            v.iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(","),
        ),
        Value::Bytes(_) => None,
    }
}

impl Work<'_> {
    pub(super) fn draft(
        &mut self,
        model: ModelKind,
        id: Uuid,
        action: Action,
        data: Fields,
        groups: Vec<Uuid>,
        row_groups: Vec<Uuid>,
    ) {
        self.drafts.push(SyncAction {
            sync_id: 0,
            model,
            model_id: id,
            action,
            data,
            groups,
            row_groups,
            tx_id: self.tx_id,
            actor_id: self.p.user_id,
            ts: self.ts,
        });
    }

    pub(super) fn derived_id(&mut self) -> Uuid {
        self.derived += 1;
        Uuid::new_v5(
            &NS,
            &[
                self.tx_id.as_bytes().as_slice(),
                &self.derived.to_le_bytes(),
            ]
            .concat(),
        )
    }

    pub(super) async fn touch_user(&mut self, user: Uuid) -> Result<(), Reject> {
        if self.touched.contains_key(&user) {
            return Ok(());
        }
        let ms = self.tx.find(ModelKind::Membership, "user_id", user).await?;
        let (g, _) = authz::groups_from_memberships(self.ws, user, &ms);
        self.touched.insert(user, g);
        Ok(())
    }

    pub(super) async fn history(
        &mut self,
        issue: &Row,
        field: &str,
        from: Option<&Value>,
        to: Option<&Value>,
    ) -> Result<(), Reject> {
        let id = self.derived_id();
        let team = issue.id_field("team_id").unwrap_or_default();
        let mut f = Fields::new();
        f.insert("id".into(), Value::Id(id));
        f.insert("team_id".into(), Value::Id(team));
        f.insert("issue_id".into(), Value::Id(issue.id));
        f.insert("actor_id".into(), Value::Id(self.p.user_id));
        f.insert("field".into(), Value::Str(field.to_string()));
        f.insert(
            "from_value".into(),
            history_text(from).map_or(Value::Null, Value::Str),
        );
        f.insert(
            "to_value".into(),
            history_text(to).map_or(Value::Null, Value::Str),
        );
        f.insert("created_at".into(), Value::Int(self.ts));
        let mut row = Row::new(ModelKind::IssueHistory, id, f.clone());
        row.groups = vec![team];
        self.tx.put(row).await?;
        self.draft(
            ModelKind::IssueHistory,
            id,
            Action::Insert,
            f,
            vec![team],
            vec![],
        );
        Ok(())
    }

    pub(super) async fn apply(&mut self, op: &Op) -> Result<(), Reject> {
        self.check_inherited(op).await?;
        self.check_waiting(op).await?;
        match op {
            Op::Insert { model, id, fields } => self.insert(*model, *id, fields).await,
            Op::Update { model, id, fields } => self.update(*model, *id, fields).await,
            Op::LoroUpdate {
                model,
                id,
                field,
                update,
            } => self.loro(*model, *id, field, update).await,
            Op::Delete { model, id } => self.delete(*model, *id, true).await,
            Op::Archive { model, id } => self.archive(*model, *id, true).await,
            Op::Unarchive { model, id } => self.archive(*model, *id, false).await,
        }
    }

    /// System-level side effect of a delete: update a referencing row (no extra authz).
    pub(super) async fn detach(&mut self, r: &Row, f: Fields) -> Result<(), Reject> {
        let mut new = r.clone();
        new.fields.extend(f.clone());
        self.tx.put(new).await?;
        self.draft(r.model, r.id, Action::Update, f, r.groups.clone(), vec![]);
        Ok(())
    }

    pub(super) async fn finish_covering(&mut self) -> Result<(), Reject> {
        let touched = std::mem::take(&mut self.touched);
        for (user, before) in touched {
            let ms = self.tx.find(ModelKind::Membership, "user_id", user).await?;
            let (after, _) = authz::groups_from_memberships(self.ws, user, &ms);
            if after == before {
                continue;
            }
            let gained: Vec<Uuid> = after
                .iter()
                .copied()
                .filter(|g| !before.contains(g))
                .collect();
            let lost: Vec<Uuid> = before
                .iter()
                .copied()
                .filter(|g| !after.contains(g))
                .collect();
            let mut d = Fields::new();
            d.insert("user_id".into(), Value::Id(user));
            d.insert("gained".into(), Value::Ids(gained));
            d.insert("lost".into(), Value::Ids(lost));
            self.draft(
                ModelKind::Membership,
                user,
                Action::Covering,
                d,
                vec![user],
                vec![],
            );
        }
        Ok(())
    }
}
