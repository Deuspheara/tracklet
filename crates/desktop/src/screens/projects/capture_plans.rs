//! Capture states `plans*`: priorities, labels and dependencies on the seeded projects
//! (offscreen harness only).
//! Owns: `seed_plan_demo`.
//! Depends on: `app/actions/project_plans.rs`.
use super::*;
use model::{Entity as _, Label};

impl Tracklet {
    /// Three projects: the first blocks the two others, one of which starts too early.
    /// Returns that early one.
    pub(super) fn seed_plan_demo(&mut self, cx: &mut Context<Self>) -> Option<Uuid> {
        let ids: Vec<Uuid> = self.lookup.projects.iter().map(|p| p.id).take(3).collect();
        let [first, later, early] = ids[..] else {
            return None;
        };
        let td = today();
        let mut ops: Vec<Op> = [(first, -40, 25), (later, 40, 95), (early, 5, 70)]
            .into_iter()
            .map(|(id, start, target)| Op::Update {
                model: ModelKind::Project,
                id,
                fields: Fields::from([
                    ("start_date".to_string(), Value::Int(td + start)),
                    ("target_date".to_string(), Value::Int(td + target)),
                    ("state".to_string(), Value::Int(i64::from(id == first))),
                ]),
            })
            .collect();
        let labels: Vec<Uuid> = ["Infrastructure", "Customer"]
            .into_iter()
            .zip([3, 1])
            .map(|(name, choice)| {
                let id = self.sync.with_core(|c| c.new_id());
                let row = Label {
                    id,
                    team_id: None,
                    name: name.into(),
                    color: hex_string(COLOR_CHOICES[choice]),
                };
                ops.push(Op::Insert {
                    model: ModelKind::Label,
                    id,
                    fields: row.to_fields(),
                });
                id
            })
            .collect();
        self.mutate(ops, cx);
        for (project, priority) in [(first, 1), (later, 3), (early, 2)] {
            self.set_project_priority(project, priority, cx);
        }
        self.toggle_project_label(first, labels[0], cx);
        self.toggle_project_label(early, labels[0], cx);
        self.toggle_project_label(early, labels[1], cx);
        self.toggle_project_blocker(later, first, cx);
        self.toggle_project_blocker(early, first, cx);
        Some(early)
    }
}
