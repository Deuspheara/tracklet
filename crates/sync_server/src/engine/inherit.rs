//! Sub-teams: what one inherits from its parent is kept in it as copies the server maintains,
//! so everything that reads a team's statuses, labels, templates or cycles works unchanged and
//! the sub-team's members can read them without being in the parent.
//!
//! Inherited statuses and cycles are the parent's alone (the sub-team makes none); labels and
//! templates may be added beside the copies. Teams nest one level.
//! Owns: `Work::{check_sub_team, check_inherited, mirror_written, mirror_removed}`.
//! Entry points: `apply`, `insert`, `update`, `delete`.
use super::{Reject, Work, rej};
use model::*;
use protocol::{Action, Op};
use uuid::Uuid;

/// What can be inherited, in the order a new sub-team copies it (templates point at the rest).
const KINDS: [(ModelKind, i64); 4] = [
    (ModelKind::WorkflowState, INHERIT_STATUSES),
    (ModelKind::Label, INHERIT_LABELS),
    (ModelKind::Cycle, INHERIT_CYCLES),
    (ModelKind::IssueTemplate, INHERIT_TEMPLATES),
];

fn bit_of(model: ModelKind) -> Option<i64> {
    KINDS.iter().find(|k| k.0 == model).map(|k| k.1)
}

impl Work<'_> {
    /// What `team` inherits, and from whom.
    async fn parent_of(&mut self, team: Uuid) -> Result<Option<(Uuid, i64)>, Reject> {
        let profile = self
            .tx
            .get(ModelKind::TeamProfile, team_profile_id(team))
            .await?;
        Ok(profile.and_then(|p| Some((p.id_field("parent_id")?, p.int("inherits")))))
    }

    /// The sub-teams of `team` that inherit `bit`.
    async fn heirs(&mut self, team: Uuid, bit: i64) -> Result<Vec<Uuid>, Reject> {
        let under = self
            .tx
            .find(ModelKind::TeamProfile, "parent_id", team)
            .await?;
        Ok(under
            .iter()
            .filter(|p| p.int("inherits") & bit != 0)
            .filter_map(|p| p.id_field("team_id"))
            .collect())
    }

    /// Whether `team` may be (or become) a sub-team as described.
    pub(super) async fn check_sub_team(
        &mut self,
        team: Uuid,
        parent: Option<Uuid>,
        inherits: i64,
    ) -> Result<(), Reject> {
        let Some(parent) = parent else {
            return match inherits {
                0 => Ok(()),
                _ => rej("only a sub-team inherits"),
            };
        };
        if parent == team || self.parent_of(parent).await?.is_some() {
            return rej("teams nest one level: choose a team that is not a sub-team");
        }
        let under = self
            .tx
            .find(ModelKind::TeamProfile, "parent_id", team)
            .await?;
        if !under.is_empty() {
            return rej("a team with sub-teams cannot become one");
        }
        // Nothing to move over: it starts out under its parent.
        let mut taken = vec![ModelKind::Issue];
        if inherits & INHERIT_STATUSES != 0 {
            taken.push(ModelKind::WorkflowState);
        }
        if inherits & INHERIT_CYCLES != 0 {
            taken.push(ModelKind::Cycle);
        }
        for model in taken {
            if !self.tx.find(model, "team_id", team).await?.is_empty() {
                return rej("only a new, empty team can be put under another");
            }
        }
        Ok(())
    }

    /// Refuse a person's change to what a sub-team inherits.
    pub(super) async fn check_inherited(&mut self, op: &Op) -> Result<(), Reject> {
        if self.p.system {
            return Ok(());
        }
        let (model, id, fields) = match op {
            Op::Insert { model, id, fields } => (*model, *id, Some(fields)),
            Op::Update { model, id, .. }
            | Op::Delete { model, id }
            | Op::Archive { model, id }
            | Op::Unarchive { model, id } => (*model, *id, None),
            Op::LoroUpdate { .. } => return Ok(()),
        };
        let bit = match model {
            ModelKind::CycleRule => INHERIT_CYCLES,
            _ => match bit_of(model) {
                Some(bit) => bit,
                None => return Ok(()),
            },
        };
        let team = match fields {
            Some(f) => f.get("team_id").and_then(Value::as_id),
            None => self
                .tx
                .get(model, id)
                .await?
                .and_then(|r| r.id_field("team_id")),
        };
        let Some(team) = team else { return Ok(()) };
        let Some((parent, inherits)) = self.parent_of(team).await? else {
            return Ok(());
        };
        if inherits & bit == 0 {
            return Ok(());
        }
        let refused = match model {
            // Its own labels and templates stand beside the copies.
            ModelKind::Label | ModelKind::IssueTemplate => {
                fields.is_none()
                    && self
                        .tx
                        .find(model, "team_id", parent)
                        .await?
                        .iter()
                        .any(|source| mirror_id(team, source.id) == id)
            }
            _ => true,
        };
        if refused {
            return rej("this is inherited from the parent team: change it there");
        }
        Ok(())
    }

    /// After a row was made or changed: copy it to the sub-teams that inherit it. A new sub-team
    /// takes everything its parent already has.
    pub(super) async fn mirror_written(&mut self, row: &Row) -> Result<(), Reject> {
        if row.model == ModelKind::TeamProfile {
            let (team, parent) = (row.id_field("team_id"), row.id_field("parent_id"));
            let (Some(team), Some(parent)) = (team, parent) else {
                return Ok(());
            };
            for (model, bit) in KINDS {
                if row.int("inherits") & bit != 0 {
                    for source in self.tx.find(model, "team_id", parent).await? {
                        self.copy_to(team, &source).await?;
                    }
                }
            }
            return Ok(());
        }
        let (Some(bit), Some(team)) = (bit_of(row.model), row.id_field("team_id")) else {
            return Ok(());
        };
        for heir in self.heirs(team, bit).await? {
            self.copy_to(heir, row).await?;
        }
        Ok(())
    }

    /// Write the copy of `source` that `team` holds.
    async fn copy_to(&mut self, team: Uuid, source: &Row) -> Result<(), Reject> {
        let id = mirror_id(team, source.id);
        let mut fields = source.fields.clone();
        fields.insert("id".into(), Value::Id(id));
        fields.insert("team_id".into(), Value::Id(team));
        if source.model == ModelKind::IssueTemplate {
            self.point_at_copies(team, &mut fields).await?;
        }
        let old = self.tx.get(source.model, id).await?;
        let groups = groups_for(source.model, self.ws, id, &fields);
        let mut copy = Row::new(source.model, id, fields.clone());
        copy.groups = groups.clone();
        let (action, data) = match &old {
            None => (Action::Insert, fields),
            Some(old) => {
                fields.retain(|k, v| old.fields.get(k) != Some(v));
                if fields.is_empty() {
                    return Ok(());
                }
                (Action::Update, fields)
            }
        };
        self.tx.put(copy).await?;
        self.draft(source.model, id, action, data, groups, vec![]);
        Ok(())
    }

    /// A copied template's status and labels become the sub-team's own copies of them; what the
    /// sub-team has no copy of is left out.
    async fn point_at_copies(&mut self, team: Uuid, fields: &mut Fields) -> Result<(), Reject> {
        if let Some(state) = fields.get("state_id").and_then(Value::as_id) {
            let copy = mirror_id(team, state);
            let there = self.tx.get(ModelKind::WorkflowState, copy).await?;
            let value = there.map_or(Value::Null, |_| Value::Id(copy));
            fields.insert("state_id".into(), value);
        }
        let labels = fields
            .get("label_ids")
            .and_then(Value::as_ids)
            .map(<[Uuid]>::to_vec);
        if let Some(labels) = labels {
            let mut kept = vec![];
            for label in labels {
                let copy = mirror_id(team, label);
                if self.tx.get(ModelKind::Label, copy).await?.is_some() {
                    kept.push(copy);
                } else if let Some(l) = self.tx.get(ModelKind::Label, label).await?
                    && l.id_field("team_id").is_none()
                {
                    kept.push(label);
                }
            }
            fields.insert("label_ids".into(), Value::Ids(kept));
        }
        Ok(())
    }

    /// After a row was removed: its copies go too. A copy still in use refuses the removal.
    pub(super) async fn mirror_removed(&mut self, row: &Row) -> Result<(), Reject> {
        let (Some(bit), Some(team)) = (bit_of(row.model), row.id_field("team_id")) else {
            return Ok(());
        };
        for heir in self.heirs(team, bit).await? {
            self.delete(row.model, mirror_id(heir, row.id), false)
                .await?;
        }
        Ok(())
    }
}
