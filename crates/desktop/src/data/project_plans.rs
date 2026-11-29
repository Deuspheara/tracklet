//! Project priority, labels and dependencies as the screens read them.
//! Owns: `ProjectPlans`, `dep_violated`, `priority_rank`. Entry point:
//! `ProjectPlans::from_pool` (from `Lookup::build`).
//! Not allowed: rendering or mutation.
use model::*;
use std::collections::{HashMap, HashSet};
use sync_client::Pool;
use uuid::Uuid;

/// What projects carry beyond their rows.
#[derive(Debug, Default)]
pub struct ProjectPlans {
    priority: HashMap<Uuid, i64>,
    labels: HashMap<Uuid, Vec<Uuid>>,
    /// Blockers by the project they block, and the reverse.
    blockers: HashMap<Uuid, Vec<Uuid>>,
    blocking: HashMap<Uuid, Vec<Uuid>>,
}

impl ProjectPlans {
    pub fn from_pool(pool: &Pool) -> ProjectPlans {
        let mut p = ProjectPlans::default();
        for r in pool.all(ModelKind::ProjectPlan) {
            let Some(project) = r.id_field("project_id") else {
                continue;
            };
            p.priority.insert(project, r.int("priority"));
            p.labels.insert(project, r.ids("label_ids").to_vec());
        }
        for r in pool.all(ModelKind::ProjectDependency) {
            if let (Some(blocked), Some(blocker)) =
                (r.id_field("project_id"), r.id_field("blocker_id"))
            {
                p.add(blocker, blocked);
            }
        }
        for v in p.blockers.values_mut().chain(p.blocking.values_mut()) {
            v.sort();
        }
        p
    }

    fn add(&mut self, blocker: Uuid, blocked: Uuid) {
        self.blockers.entry(blocked).or_default().push(blocker);
        self.blocking.entry(blocker).or_default().push(blocked);
    }

    /// 0 = no priority, then 1 (urgent) to 4 (low).
    pub fn priority(&self, project: Uuid) -> i64 {
        self.priority.get(&project).copied().unwrap_or(0)
    }

    pub fn labels(&self, project: Uuid) -> &[Uuid] {
        self.labels.get(&project).map_or(&[], Vec::as_slice)
    }

    /// The projects that must finish before this one can.
    pub fn blockers(&self, project: Uuid) -> &[Uuid] {
        self.blockers.get(&project).map_or(&[], Vec::as_slice)
    }

    /// The projects waiting on this one.
    pub fn blocking(&self, project: Uuid) -> &[Uuid] {
        self.blocking.get(&project).map_or(&[], Vec::as_slice)
    }

    /// Whether making `blocker` block `blocked` would make a project wait on itself.
    pub fn would_loop(&self, blocker: Uuid, blocked: Uuid) -> bool {
        let mut seen = HashSet::new();
        let mut next = vec![blocker];
        while let Some(p) = next.pop() {
            if p == blocked {
                return true;
            }
            if seen.insert(p) {
                next.extend_from_slice(self.blockers(p));
            }
        }
        false
    }
}

/// Whether a dependency is broken by the dates: the blocked project starts before its blocker
/// is meant to finish. A completed or canceled blocker holds nothing back.
pub fn dep_violated(blocker_state: i64, target: Option<i64>, blocked_start: Option<i64>) -> bool {
    !matches!(blocker_state, 2 | 3)
        && matches!((target, blocked_start), (Some(t), Some(s)) if s < t)
}

/// Sort key of a priority: urgent first, no priority last.
pub fn priority_rank(priority: i64) -> i64 {
    if priority == 0 { 5 } else { priority }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_are_found_through_other_projects() {
        let [a, b, c] = [1, 2, 3].map(Uuid::from_u128);
        let mut p = ProjectPlans::default();
        p.add(a, b);
        p.add(b, c);
        assert!(p.would_loop(c, a) && p.would_loop(b, a) && p.would_loop(a, a));
        assert!(!p.would_loop(a, c));
    }

    #[test]
    fn only_an_unfinished_blocker_that_ends_too_late_breaks_a_dependency() {
        assert!(dep_violated(1, Some(10), Some(9)));
        assert!(!dep_violated(1, Some(10), Some(10)));
        assert!(!dep_violated(2, Some(10), Some(1)));
        assert!(!dep_violated(1, None, Some(1)) && !dep_violated(1, Some(10), None));
    }
}
