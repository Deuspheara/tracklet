//! Milestone and project-update data: derived rows, ordering rules and the mutations behind them.
//! Owns: `MsRow`, `UpdateRow`, `milestone_rows`, `project_updates`, `milestone_options`,
//! `set_issue_milestone`, `save_milestone`, `delete_milestone`, `toggle_milestone_done`,
//! `move_milestone`, `post_project_update`, pure helpers `reorder_key` and `health_from_i64`.
//! Issue -> milestone links live in `IssueMilestone` rows (deterministic id per issue, so writes are
//! idempotent and old Issue rows keep decoding).
use super::projects::parse_day;
use super::*;
use crate::i18n;
use model::Entity as _;
use model::{IssueMilestone, Milestone, ProjectUpdate, fracindex, issue_milestone_id};
use protocol::Op;
use std::collections::BTreeSet;
use web_time::Instant;

/// One milestone with its derived progress.
#[derive(Clone, Debug)]
pub(crate) struct MsRow {
    pub id: Uuid,
    pub project: Uuid,
    pub name: String,
    pub description: String,
    pub target: Option<i64>,
    pub sort_key: String,
    pub completed_at: Option<i64>,
    pub issues: Vec<Uuid>,
    pub done: usize,
    pub total: usize,
}

impl MsRow {
    /// Completed fraction of its issues; a manually completed milestone counts as full.
    pub fn frac(&self) -> f32 {
        if self.completed_at.is_some() {
            1.
        } else if self.total == 0 {
            0.
        } else {
            self.done as f32 / self.total as f32
        }
    }
}

/// One posted project status update.
#[derive(Clone, Debug)]
pub(crate) struct UpdateRow {
    pub id: Uuid,
    pub author: Uuid,
    pub health: Health,
    pub body: String,
    pub at: i64,
}

/// New sort key for moving `keys[from]` by `delta` positions (`keys` ascending). `None` when the move
/// is a no-op (already at the edge).
pub(crate) fn reorder_key(keys: &[String], from: usize, delta: isize) -> Option<String> {
    let to = from as isize + delta;
    if from >= keys.len() || to < 0 || to as usize >= keys.len() || delta == 0 {
        return None;
    }
    let to = to as usize;
    let others: Vec<&String> = keys
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != from)
        .map(|(_, k)| k)
        .collect();
    let before = to.checked_sub(1).map(|i| others[i].as_str());
    let after = others.get(to).map(|k| k.as_str());
    Some(fracindex::between(before, after))
}

impl Tracklet {
    /// Milestones of a project in display order, with issue scope.
    pub(crate) fn milestone_rows(&self, project: Uuid) -> Vec<MsRow> {
        let mut rows: Vec<MsRow> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Milestone, "project_id", project)
                .map(|r| MsRow {
                    id: r.id,
                    project,
                    name: r.str("name").into(),
                    description: r
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .into(),
                    target: r.get("target_date").and_then(Value::as_int),
                    sort_key: r.str("sort_key").into(),
                    completed_at: r.get("completed_at").and_then(Value::as_int),
                    issues: c
                        .pool
                        .by_index(ModelKind::IssueMilestone, "milestone_id", r.id)
                        .filter_map(|l| l.id_field("issue_id"))
                        .collect(),
                    done: 0,
                    total: 0,
                })
                .collect()
        });
        rows.sort_by(|a, b| (&a.sort_key, a.id).cmp(&(&b.sort_key, b.id)));
        for m in &mut rows {
            // Links to issues of other projects (moved since) do not count.
            let in_project: BTreeSet<Uuid> = self.project_issue_ids(project).into_iter().collect();
            m.issues.retain(|i| in_project.contains(i));
            m.issues.sort();
            let (done, _, total) = self.scope_of(m.issues.iter().copied());
            m.done = done;
            m.total = total;
        }
        rows
    }

    /// The milestone an issue is linked to.
    #[allow(dead_code)] // public surface for the issue property rail (pickers owner wires it)
    pub(crate) fn milestone_of_issue(&self, issue: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::IssueMilestone, issue_milestone_id(issue))
                .and_then(|r| r.id_field("milestone_id"))
        })
    }

    /// Options for a milestone picker: `(None, "No milestone")` first, then the milestones of the
    /// issue's project (`project`), in project order. Empty list when the issue has no project.
    #[allow(dead_code)] // public surface for the issue property rail (pickers owner wires it)
    pub(crate) fn milestone_options(&self, project: Option<Uuid>) -> Vec<(Option<Uuid>, String)> {
        let Some(p) = project else { return vec![] };
        let mut v = vec![(None, i18n::t(i18n::MAC_PROJECTS_NO_MILESTONE).to_string())];
        v.extend(
            self.milestone_rows(p)
                .into_iter()
                .map(|m| (Some(m.id), m.name)),
        );
        v
    }

    /// Newest-first updates of a project.
    pub(crate) fn project_updates(&self, project: Uuid) -> Vec<UpdateRow> {
        let mut v: Vec<UpdateRow> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::ProjectUpdate, "project_id", project)
                .map(|r| UpdateRow {
                    id: r.id,
                    author: r.id_field("author_id").unwrap_or_default(),
                    health: health_from_i64(r.int("health")),
                    body: r.str("body").into(),
                    at: r.int("created_at"),
                })
                .collect()
        });
        v.sort_by_key(|u| (std::cmp::Reverse(u.at), u.id));
        v
    }

    /// Link (or unlink with `None`) an issue to a milestone. Idempotent: one row per issue.
    #[allow(dead_code)] // public surface for the issue property rail (pickers owner wires it)
    pub(crate) fn set_issue_milestone(
        &mut self,
        issue: Uuid,
        milestone: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let link = issue_milestone_id(issue);
        let (exists, team) = self.sync.read(|c| {
            (
                c.pool.get(ModelKind::IssueMilestone, link).is_some(),
                c.pool
                    .get(ModelKind::Issue, issue)
                    .and_then(|r| r.id_field("team_id")),
            )
        });
        let op = if exists {
            let mut f = Fields::new();
            f.insert(
                "milestone_id".into(),
                milestone.map_or(Value::Null, Value::Id),
            );
            Op::Update {
                model: ModelKind::IssueMilestone,
                id: link,
                fields: f,
            }
        } else if let (Some(team_id), Some(_)) = (team, milestone) {
            Op::Insert {
                model: ModelKind::IssueMilestone,
                id: link,
                fields: IssueMilestone {
                    id: link,
                    team_id,
                    issue_id: issue,
                    milestone_id: milestone,
                }
                .to_fields(),
            }
        } else {
            return;
        };
        ui::motion::flash([issue.as_u128()]);
        self.mutate(vec![op], cx);
    }

    /// Create (`id == None`) or edit a milestone from the dialog inputs.
    pub(crate) fn save_milestone(
        &mut self,
        project: Uuid,
        id: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let name = self.proj.name.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.proj.error = Some(i18n::t(i18n::MAC_PROJECTS_NAME_IS_REQUIRED).into());
            cx.notify();
            return;
        }
        let tgt = self.proj.target.read(cx).text().trim().to_string();
        let target = if tgt.is_empty() {
            None
        } else if let Some(d) = parse_day(&tgt) {
            Some(d)
        } else {
            self.proj.error = Some(i18n::t(i18n::MAC_PROJECTS_DATES_FORM).into());
            cx.notify();
            return;
        };
        let desc = self.proj.summary.read(cx).text().trim().to_string();
        let desc = (!desc.is_empty()).then_some(desc);
        let op = if let Some(id) = id {
            let mut f = Fields::new();
            f.insert("name".into(), Value::Str(name.clone()));
            f.insert("description".into(), desc.map_or(Value::Null, Value::Str));
            f.insert("target_date".into(), target.map_or(Value::Null, Value::Int));
            Op::Update {
                model: ModelKind::Milestone,
                id,
                fields: f,
            }
        } else {
            let last = self
                .milestone_rows(project)
                .last()
                .map(|m| m.sort_key.clone());
            let nid = self.sync.with_core(|c| c.new_id());
            Op::Insert {
                model: ModelKind::Milestone,
                id: nid,
                fields: Milestone {
                    id: nid,
                    project_id: project,
                    name: name.clone(),
                    description: desc,
                    target_date: target,
                    sort_key: fracindex::between(last.as_deref(), None),
                    completed_at: None,
                }
                .to_fields(),
            }
        };
        self.mutate(vec![op], cx);
        self.proj.dlg = None;
        self.toasts.push((
            if id.is_some() {
                i18n::fill(i18n::t(i18n::MAC_PROJECTS_SAVED_NAME), "name", &name)
            } else {
                i18n::fill(i18n::t(i18n::MAC_PROJECTS_CREATED_MILESTONE), "name", &name)
            },
            Instant::now(),
        ));
        cx.notify();
    }

    /// Delete a milestone; linked issues are detached by the server.
    pub(crate) fn delete_milestone(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.mutate(
            vec![Op::Delete {
                model: ModelKind::Milestone,
                id,
            }],
            cx,
        );
        self.toasts.push((
            i18n::t(i18n::MAC_PROJECTS_MILESTONE_DELETED).into(),
            Instant::now(),
        ));
    }

    /// Mark a milestone completed (or reopen it).
    pub(crate) fn toggle_milestone_done(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let done = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Milestone, id)
                .is_some_and(|r| r.get("completed_at").is_some_and(|v| !v.is_null()))
        });
        let mut f = Fields::new();
        f.insert(
            "completed_at".into(),
            if done {
                Value::Null
            } else {
                Value::Int(display_now_ms())
            },
        );
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Milestone,
                id,
                fields: f,
            }],
            cx,
        );
    }

    /// Move a milestone one place up (`delta < 0`) or down within its project.
    pub(crate) fn move_milestone(
        &mut self,
        project: Uuid,
        id: Uuid,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        let rows = self.milestone_rows(project);
        let keys: Vec<String> = rows.iter().map(|m| m.sort_key.clone()).collect();
        let Some(from) = rows.iter().position(|m| m.id == id) else {
            return;
        };
        let Some(key) = reorder_key(&keys, from, delta) else {
            return;
        };
        let mut f = Fields::new();
        f.insert("sort_key".into(), Value::Str(key));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Milestone,
                id,
                fields: f,
            }],
            cx,
        );
    }

    /// Post the status update typed in the dialog (body in `proj.summary`, health in `proj.u_health`).
    pub(crate) fn post_project_update(&mut self, project: Uuid, cx: &mut Context<Self>) {
        let body = self.proj.summary.read(cx).text().trim().to_string();
        let nid = self.sync.with_core(|c| c.new_id());
        let upd = ProjectUpdate {
            id: nid,
            project_id: project,
            author_id: self.me,
            health: self.proj.u_health,
            body,
            created_at: display_now_ms(),
        };
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::ProjectUpdate,
                id: nid,
                fields: upd.to_fields(),
            }],
            cx,
        );
        self.proj.dlg = None;
        self.toasts.push((
            i18n::t(i18n::MAC_PROJECTS_UPDATE_POSTED).into(),
            Instant::now(),
        ));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(n: usize) -> Vec<String> {
        fracindex::spread(n)
    }

    #[test]
    fn reorder_moves_between_neighbours() {
        let k = keys(4);
        // move item 0 down one place: lands between k[1] and k[2]
        let nk = reorder_key(&k, 0, 1).unwrap();
        assert!(nk > k[1] && nk < k[2]);
        // move item 3 up two places: between k[0] and k[1]
        let nk = reorder_key(&k, 3, -2).unwrap();
        assert!(nk > k[0] && nk < k[1]);
        // move to the very top
        let nk = reorder_key(&k, 1, -1).unwrap();
        assert!(nk < k[0]);
    }

    #[test]
    fn reorder_at_edges_is_noop() {
        let k = keys(3);
        assert!(reorder_key(&k, 0, -1).is_none());
        assert!(reorder_key(&k, 2, 1).is_none());
        assert!(reorder_key(&k, 1, 0).is_none());
        assert!(reorder_key(&[], 0, 1).is_none());
    }

    #[test]
    fn health_roundtrip() {
        for h in [Health::OnTrack, Health::AtRisk, Health::OffTrack] {
            assert_eq!(health_from_i64(health_to_i64(h)), h);
        }
    }
}
