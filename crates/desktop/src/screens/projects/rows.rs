//! Derived project rows: scope counts and the sorted / filtered `PRow` list.
//! Owns: `scope_of`, `project_issue_ids`, `project_rows`, `project_in_team`.
//! Depends on: `state::PRow`, `crate::data`.
use super::*;

impl Tracklet {
    /// (done, started, total) of the live issues (canceled ones are out of scope).
    pub(crate) fn scope_of(&self, ids: impl Iterator<Item = Uuid>) -> (usize, usize, usize) {
        let l = &self.lookup;
        self.sync.read(|c| {
            let (mut done, mut started, mut total) = (0, 0, 0);
            for id in ids {
                let Some(r) = c.pool.get(ModelKind::Issue, id) else {
                    continue;
                };
                if !matches!(r.get("archived_at"), Some(Value::Null)) {
                    continue;
                }
                let kind = r
                    .id_field("state_id")
                    .and_then(|s| l.states.get(&s))
                    .map_or(1, |s| s.kind);
                if kind == STATE_CANCELED {
                    continue;
                }
                total += 1;
                match kind {
                    STATE_DONE => done += 1,
                    STATE_STARTED => started += 1,
                    _ => {}
                }
            }
            (done, started, total)
        })
    }

    /// Ids of the issues that belong to a project.
    pub(crate) fn project_issue_ids(&self, id: Uuid) -> Vec<Uuid> {
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "project_id", id)
                .map(|r| r.id)
                .collect()
        })
    }

    /// Whether a project belongs to a team: a team it was added to, or, for a project no team
    /// was set on, a team that has issues in it.
    pub(crate) fn project_in_team(&self, project: Uuid, team: Uuid) -> bool {
        let teams = self.project_teams(project);
        if !teams.is_empty() {
            return teams.contains(&team);
        }
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "project_id", project)
                .any(|r| r.id_field("team_id") == Some(team))
        })
    }

    /// Those of `ids` that are live projects (an archived one holds nothing back).
    fn known_projects(&self, ids: &[Uuid]) -> Vec<Uuid> {
        let live = &self.lookup.projects;
        ids.iter()
            .copied()
            .filter(|id| live.iter().any(|p| p.id == *id))
            .collect()
    }

    /// Whether `blocked` starts before `blocker` is meant to finish.
    pub(crate) fn dependency_violated(&self, blocker: Uuid, blocked: Uuid) -> bool {
        self.sync.read(|c| {
            let get = |id| c.pool.get(ModelKind::Project, id);
            let (Some(a), Some(b)) = (get(blocker), get(blocked)) else {
                return false;
            };
            let day = |r: &Row, field| r.get(field).and_then(Value::as_int);
            dep_violated(a.int("state"), day(a, "target_date"), day(b, "start_date"))
        })
    }

    /// Rows for the projects screens; archived projects only when "Show archived" is on.
    pub(crate) fn project_rows(&self) -> Vec<PRow> {
        self.project_rows_in(self.proj.show_archived)
    }

    /// Latest posted health of a project, when it has an update.
    fn latest_update_health(&self, project: Uuid) -> Option<Health> {
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::ProjectUpdate, "project_id", project)
                .max_by_key(|r| (r.int("created_at"), r.id))
                .map(|r| health_from_i64(r.int("health")))
        })
    }

    /// Project rows, optionally including the archived ones (detail page, restore).
    pub(crate) fn project_rows_in(&self, include_archived: bool) -> Vec<PRow> {
        let l = &self.lookup;
        let td = today();
        let archived: Vec<ProjectInfo> = if include_archived {
            self.sync.read(|c| {
                c.pool
                    .all(ModelKind::Project)
                    .filter(|r| !matches!(r.get("archived_at"), Some(Value::Null)))
                    .map(|r| ProjectInfo {
                        id: r.id,
                        name: r.str("name").into(),
                        color: ui::parse_hex(r.str("color")),
                        icon: icon_of(c, r.id),
                        state: r.int("state"),
                        target: r.get("target_date").and_then(Value::as_int),
                    })
                    .collect()
            })
        } else {
            vec![]
        };
        let n_live = l.projects.len();
        l.projects
            .iter()
            .chain(archived.iter())
            .enumerate()
            .map(|(i, p)| {
                let (done, started, total) =
                    self.scope_of(self.project_issue_ids(p.id).into_iter());
                let (summary, lead, start) = self.sync.read(|c| {
                    let r = c.pool.get(ModelKind::Project, p.id);
                    (
                        r.map(|r| r.str("summary").to_string()).unwrap_or_default(),
                        r.and_then(|r| r.id_field("lead_id")),
                        r.and_then(|r| r.get("start_date").and_then(Value::as_int)),
                    )
                });
                let is_archived = i >= n_live;
                let posted = self.latest_update_health(p.id);
                let health = (p.state < 2 || p.state == 4).then(|| {
                    let frac = if total == 0 {
                        0.
                    } else {
                        done as f32 / total as f32
                    };
                    if let Some(h) = posted {
                        return h;
                    }
                    match (start, p.target) {
                        (Some(s), Some(t)) if t > s => {
                            let elapsed = ((td - s) as f32 / (t - s) as f32).clamp(0., 1.);
                            if td > t && frac < 1. {
                                Health::OffTrack
                            } else if elapsed - frac < 0.15 {
                                Health::OnTrack
                            } else if elapsed - frac < 0.35 {
                                Health::AtRisk
                            } else {
                                Health::OffTrack
                            }
                        }
                        _ => Health::OnTrack,
                    }
                });
                let plans = &l.project_plans;
                let blockers = self.known_projects(plans.blockers(p.id));
                let violated = blockers.iter().any(|b| self.dependency_violated(*b, p.id));
                let mut labels: Vec<Uuid> = plans.labels(p.id).to_vec();
                labels.retain(|id| l.labels.contains_key(id));
                PRow {
                    priority: plans.priority(p.id),
                    labels,
                    blockers,
                    blocking: self.known_projects(plans.blocking(p.id)),
                    violated,
                    id: p.id,
                    name: p.name.clone(),
                    color: p.color,
                    icon: p.icon,
                    summary,
                    state: p.state,
                    lead: lead.map(|u| (u, l.user_name(u))),
                    start,
                    target: p.target,
                    done,
                    started,
                    total,
                    health,
                    archived: is_archived,
                }
            })
            .collect()
    }
}
