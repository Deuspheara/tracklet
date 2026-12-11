//! Where an initiative sits, its priority and its labels: the plan row is written on first use,
//! and a parent that would make a loop or nest too deep is refused.
//! Owns: `Tracklet::{set_initiative_parent, set_initiative_priority,
//! toggle_initiative_label}`.
//! Entry points: the initiative page's menus (`screens/initiatives/parts/plan_menus.rs`).
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::initiative_can_nest;
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// Put an initiative under `parent`, or at the top level.
    pub(crate) fn set_initiative_parent(
        &mut self,
        id: Uuid,
        parent: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let rows = self.initiative_rows();
        let Some(row) = rows.iter().find(|r| r.id == id) else {
            return;
        };
        if row.parent == parent {
            return;
        }
        if parent.is_some_and(|p| !initiative_can_nest(&rows, id, p)) {
            let why = i18n::fill(
                i18n::t(i18n::MAC_APP_INITIATIVE_NEST),
                "max",
                MAX_INITIATIVE_DEPTH,
            );
            self.toasts.push((why, Instant::now()));
            cx.notify();
            return;
        }
        let (priority, labels) = (row.priority, row.labels.clone());
        self.write_initiative_plan(id, (parent, priority, labels), "parent_id", cx);
    }

    pub(crate) fn set_initiative_priority(
        &mut self,
        id: Uuid,
        priority: i64,
        cx: &mut Context<Self>,
    ) {
        if let Some(row) = self.initiative(id).filter(|r| r.priority != priority) {
            let plan = (row.parent, priority, row.labels);
            self.write_initiative_plan(id, plan, "priority", cx);
        }
    }

    pub(crate) fn toggle_initiative_label(
        &mut self,
        id: Uuid,
        label: Uuid,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.initiative(id) else {
            return;
        };
        let mut labels = row.labels;
        match labels.iter().position(|l| *l == label) {
            Some(i) => _ = labels.remove(i),
            None => labels.push(label),
        }
        let plan = (row.parent, row.priority, labels);
        self.write_initiative_plan(id, plan, "label_ids", cx);
    }

    /// Insert the plan row, or change the one field of it that `field` names.
    fn write_initiative_plan(
        &mut self,
        initiative: Uuid,
        (parent_id, priority, label_ids): (Option<Uuid>, i64, Vec<Uuid>),
        field: &str,
        cx: &mut Context<Self>,
    ) {
        let id = initiative_plan_id(initiative);
        let row = InitiativePlan {
            id,
            initiative_id: initiative,
            parent_id,
            priority,
            label_ids,
        };
        let model = ModelKind::InitiativePlan;
        let exists = self.sync.read(|c| c.pool.get(model, id).is_some());
        let mut fields = row.to_fields();
        let op = if exists {
            fields.retain(|name, _| name == field);
            Op::Update { model, id, fields }
        } else {
            Op::Insert { model, id, fields }
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }
}
