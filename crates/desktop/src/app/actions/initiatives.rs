//! Initiative mutations and the reads several screens share: create and edit, delete (archive)
//! and restore, project membership, status updates, rolled-up progress.
//!
//! Owns: `impl Tracklet` methods for this concern. Entry points: `create_initiative`,
//! `save_initiative`, `delete_initiative`, `set_initiative_project`,
//! `remove_initiative_project`, `post_initiative_update`.
//! Invariant: deleting archives the initiative, so undo (here or on another device) gets it back
//! with its projects and everyone's updates.
use crate::app::{InitiativeDraft, Tracklet};
use crate::data::{
    InitiativeRow, InitiativeUpdateRow, Scope, display_now_ms, initiative_family,
    initiative_project_ids, initiative_row, initiative_rows, initiative_updates,
    initiatives_of_project,
};
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

fn field(name: &str, value: Value) -> Fields {
    let mut f = Fields::new();
    f.insert(name.into(), value);
    f
}

fn update_op(id: Uuid, fields: Fields) -> Op {
    Op::Update {
        model: ModelKind::Initiative,
        id,
        fields,
    }
}

impl Tracklet {
    pub(crate) fn initiative(&self, id: Uuid) -> Option<InitiativeRow> {
        self.sync.read(|c| initiative_row(c, id))
    }

    /// Live initiatives in list order.
    pub(crate) fn initiative_rows(&self) -> Vec<InitiativeRow> {
        self.sync.read(initiative_rows)
    }

    /// Live projects of an initiative, by name.
    pub(crate) fn initiative_project_ids(&self, id: Uuid) -> Vec<Uuid> {
        self.sync.read(|c| initiative_project_ids(c, id))
    }

    /// Live initiatives a project is part of.
    pub(crate) fn project_initiatives(&self, project: Uuid) -> Vec<InitiativeRow> {
        self.sync.read(|c| initiatives_of_project(c, project))
    }

    pub(crate) fn initiative_updates(&self, id: Uuid) -> Vec<InitiativeUpdateRow> {
        self.sync.read(|c| initiative_updates(c, id))
    }

    /// The projects of an initiative and of every initiative under it, once each.
    pub(crate) fn initiative_family_projects(&self, id: Uuid) -> Vec<Uuid> {
        let family = initiative_family(&self.initiative_rows(), id);
        let mut all: Vec<Uuid> = self.sync.read(|c| {
            family
                .iter()
                .flat_map(|i| initiative_project_ids(c, *i))
                .collect()
        });
        all.sort();
        all.dedup();
        all
    }

    /// Progress of an initiative: the issues of its projects and of its sub-initiatives',
    /// added up.
    pub(crate) fn initiative_scope(&self, id: Uuid) -> Scope {
        let mut all = Scope::default();
        for p in self.initiative_family_projects(id) {
            let (done, started, total) = self.scope_of(self.project_issue_ids(p).into_iter());
            all.add(Scope {
                done,
                started,
                total,
            });
        }
        all
    }

    /// Create an initiative; `None` (and a toast saying why) when it is not valid.
    pub(crate) fn create_initiative(
        &mut self,
        d: InitiativeDraft,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let id = self.sync.with_core(|c| c.new_id());
        let row = Initiative {
            id,
            name: d.name,
            summary: d.summary,
            description: d.description,
            status: d.status,
            owner_id: d.owner,
            target_date: d.target,
            color: d.color,
            created_at: display_now_ms(),
            archived_at: None,
        };
        let mut ops = vec![Op::Insert {
            model: ModelKind::Initiative,
            id,
            fields: row.to_fields(),
        }];
        if let Some(parent) = d.parent {
            let plan = InitiativePlan {
                id: initiative_plan_id(id),
                initiative_id: id,
                parent_id: Some(parent),
                priority: 0,
                label_ids: vec![],
            };
            ops.push(Op::Insert {
                model: ModelKind::InitiativePlan,
                id: plan.id,
                fields: plan.to_fields(),
            });
        }
        let message = i18n::fill(i18n::t(i18n::MAC_APP_CREATED), "name", &row.name);
        self.mutate_with_undo_toast(ops, message, cx);
        self.initiative(id).map(|_| id)
    }

    /// Write the fields of `d` that differ from the row (so an edit made elsewhere to another
    /// property survives).
    pub(crate) fn save_initiative(&mut self, id: Uuid, d: InitiativeDraft, cx: &mut Context<Self>) {
        let Some(old) = self
            .sync
            .read(|c| c.pool.get(ModelKind::Initiative, id).cloned())
        else {
            return;
        };
        let new: Fields = [
            ("name", Value::Str(d.name)),
            ("summary", Value::Str(d.summary)),
            ("description", Value::Str(d.description)),
            ("status", Value::Int(d.status)),
            ("owner_id", d.owner.map_or(Value::Null, Value::Id)),
            ("target_date", d.target.map_or(Value::Null, Value::Int)),
            ("color", Value::Str(d.color)),
        ]
        .into_iter()
        .filter(|(k, v)| old.get(k) != Some(v))
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        if !new.is_empty() {
            self.mutate(vec![update_op(id, new)], cx);
        }
    }

    pub(crate) fn set_initiative_status(&mut self, id: Uuid, status: i64, cx: &mut Context<Self>) {
        if self.initiative(id).is_some_and(|i| i.status != status) {
            self.mutate(vec![update_op(id, field("status", Value::Int(status)))], cx);
        }
    }

    pub(crate) fn set_initiative_owner(
        &mut self,
        id: Uuid,
        owner: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        if self.initiative(id).is_some_and(|i| i.owner != owner) {
            let value = owner.map_or(Value::Null, Value::Id);
            self.mutate(vec![update_op(id, field("owner_id", value))], cx);
        }
    }

    /// Delete an initiative (its projects stay), with an Undo toast.
    pub(crate) fn delete_initiative(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(row) = self.initiative(id).filter(|r| !r.deleted) else {
            return;
        };
        let op = Op::Archive {
            model: ModelKind::Initiative,
            id,
        };
        self.mutate_with_undo_toast(
            vec![op],
            i18n::fill(i18n::t(i18n::MAC_APP_DELETED), "name", &row.name),
            cx,
        );
    }

    /// Bring a deleted initiative back.
    pub(crate) fn restore_initiative(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let op = Op::Unarchive {
            model: ModelKind::Initiative,
            id,
        };
        self.mutate(vec![op], cx);
        self.toasts.push((
            i18n::t(i18n::MAC_APP_INITIATIVE_RESTORED).into(),
            Instant::now(),
        ));
    }

    /// Whether `project` is in `initiative`.
    pub(crate) fn initiative_has_project(&self, initiative: Uuid, project: Uuid) -> bool {
        let id = initiative_project_id(initiative, project);
        self.sync
            .read(|c| c.pool.get(ModelKind::InitiativeProject, id).is_some())
    }

    fn membership_op(&self, initiative: Uuid, project: Uuid, on: bool) -> Option<Op> {
        if self.initiative_has_project(initiative, project) == on {
            return None;
        }
        let id = initiative_project_id(initiative, project);
        let model = ModelKind::InitiativeProject;
        Some(if on {
            let link = InitiativeProject {
                id,
                initiative_id: initiative,
                project_id: project,
            };
            Op::Insert {
                model,
                id,
                fields: link.to_fields(),
            }
        } else {
            Op::Delete { model, id }
        })
    }

    /// Put a project in an initiative or take it out (idempotent, undoable with Cmd-Z).
    pub(crate) fn set_initiative_project(
        &mut self,
        initiative: Uuid,
        project: Uuid,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(op) = self.membership_op(initiative, project, on) {
            self.mutate(vec![op], cx);
        }
    }

    /// Take a project out of an initiative from its row, with an Undo toast.
    pub(crate) fn remove_initiative_project(
        &mut self,
        initiative: Uuid,
        project: Uuid,
        cx: &mut Context<Self>,
    ) {
        let name = self
            .lookup
            .projects
            .iter()
            .find(|p| p.id == project)
            .map_or_else(
                || i18n::t(i18n::MAC_APP_PROJECT).to_string(),
                |p| p.name.clone(),
            );
        if let Some(op) = self.membership_op(initiative, project, false) {
            self.mutate_with_undo_toast(
                vec![op],
                i18n::fill(i18n::t(i18n::MAC_APP_REMOVED), "name", name),
                cx,
            );
        }
    }

    /// Post a status update (`health`: 0 on track, 1 at risk, 2 off track).
    pub(crate) fn post_initiative_update(
        &mut self,
        initiative: Uuid,
        health: i64,
        body: String,
        cx: &mut Context<Self>,
    ) {
        let id = self.sync.with_core(|c| c.new_id());
        let update = InitiativeUpdate {
            id,
            initiative_id: initiative,
            author_id: self.me,
            health,
            body,
            created_at: display_now_ms(),
        };
        let op = Op::Insert {
            model: ModelKind::InitiativeUpdate,
            id,
            fields: update.to_fields(),
        };
        self.mutate_with_undo_toast(vec![op], i18n::t(i18n::MAC_APP_UPDATE_POSTED).into(), cx);
    }

    /// Delete one of my own updates, with an Undo toast.
    pub(crate) fn delete_initiative_update(&mut self, update: Uuid, cx: &mut Context<Self>) {
        let op = Op::Delete {
            model: ModelKind::InitiativeUpdate,
            id: update,
        };
        self.mutate_with_undo_toast(vec![op], i18n::t(i18n::MAC_APP_UPDATE_DELETED).into(), cx);
    }
}
