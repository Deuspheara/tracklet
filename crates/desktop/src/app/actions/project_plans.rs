//! A project's priority, labels and dependencies: the plan row is written on first use, and a
//! dependency that would make a project wait on itself is refused.
//! Owns: `Tracklet::{set_project_priority, toggle_project_label, toggle_project_blocker}`.
//! Entry points: the project overview's menus (`screens/project_detail/plan_menu.rs`).
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub(crate) fn set_project_priority(
        &mut self,
        project: Uuid,
        priority: i64,
        cx: &mut Context<Self>,
    ) {
        let labels = self.lookup.project_plans.labels(project).to_vec();
        self.write_project_plan(project, priority, labels, "priority", cx);
    }

    pub(crate) fn toggle_project_label(
        &mut self,
        project: Uuid,
        label: Uuid,
        cx: &mut Context<Self>,
    ) {
        let plans = &self.lookup.project_plans;
        let (priority, mut labels) = (plans.priority(project), plans.labels(project).to_vec());
        match labels.iter().position(|l| *l == label) {
            Some(i) => _ = labels.remove(i),
            None => labels.push(label),
        }
        self.write_project_plan(project, priority, labels, "label_ids", cx);
    }

    /// Insert the plan row, or change the one field of it that `field` names.
    fn write_project_plan(
        &mut self,
        project: Uuid,
        priority: i64,
        label_ids: Vec<Uuid>,
        field: &str,
        cx: &mut Context<Self>,
    ) {
        let id = project_plan_id(project);
        let row = ProjectPlan {
            id,
            project_id: project,
            priority,
            label_ids,
        };
        let model = ModelKind::ProjectPlan;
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

    /// Add or remove "`blocker` blocks `project`".
    pub(crate) fn toggle_project_blocker(
        &mut self,
        project: Uuid,
        blocker: Uuid,
        cx: &mut Context<Self>,
    ) {
        let id = project_dependency_id(blocker, project);
        let model = ModelKind::ProjectDependency;
        let exists = self.sync.read(|c| c.pool.get(model, id).is_some());
        let op = if exists {
            Op::Delete { model, id }
        } else {
            if self.lookup.project_plans.would_loop(blocker, project) {
                let why = i18n::t(i18n::MAC_APP_THESE_PROJECTS_WOULD_END_UP_WAITING);
                self.toasts.push((why.into(), Instant::now()));
                cx.notify();
                return;
            }
            let row = ProjectDependency {
                id,
                project_id: project,
                blocker_id: blocker,
            };
            Op::Insert {
                model,
                id,
                fields: row.to_fields(),
            }
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }
}
