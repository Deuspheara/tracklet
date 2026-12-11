//! Initiatives read from the pool: rows, project memberships in both directions, posted updates
//! and the progress rolled up from their projects. Archived initiatives are deleted ones.
//!
//! Owns: `InitiativeRow`, `InitiativeUpdateRow`, `Scope`, `INITIATIVE_STATUSES`,
//! `initiative_status`, `initiative_row`, `initiative_rows`, `initiative_project_ids`,
//! `initiatives_of_project`, `initiative_updates`.
//! Entry points: `initiative_rows(core)`. How they nest is in `initiative_tree.rs`.
//! Not allowed: rendering or mutation.
use crate::i18n;
use gpui::Hsla;
use model::*;
use sync_client::ClientCore;
use ui::parse_hex;
use uuid::Uuid;

/// Status values in the order lists and menus show them.
pub const INITIATIVE_STATUSES: [i64; 5] = [
    INITIATIVE_ACTIVE,
    INITIATIVE_PLANNED,
    INITIATIVE_PROPOSED,
    INITIATIVE_COMPLETED,
    INITIATIVE_CANCELED,
];

/// Name and status glyph kind (the workflow glyphs: 0 backlog, 1 todo, 2 started, 3 done,
/// 4 canceled).
pub fn initiative_status(status: i64) -> (&'static str, i64) {
    match status {
        INITIATIVE_ACTIVE => (i18n::t(i18n::MAC_INITIATIVES_STATUS_ACTIVE), STATE_STARTED),
        INITIATIVE_COMPLETED => (i18n::t(i18n::MAC_INITIATIVES_STATUS_COMPLETED), STATE_DONE),
        INITIATIVE_PROPOSED => (
            i18n::t(i18n::MAC_INITIATIVES_STATUS_PROPOSED),
            STATE_BACKLOG,
        ),
        INITIATIVE_CANCELED => (
            i18n::t(i18n::MAC_INITIATIVES_STATUS_CANCELED),
            STATE_CANCELED,
        ),
        _ => (i18n::t(i18n::MAC_INITIATIVES_STATUS_PLANNED), STATE_TODO),
    }
}

/// One initiative.
#[derive(Clone, Debug)]
pub struct InitiativeRow {
    pub id: Uuid,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub status: i64,
    pub owner: Option<Uuid>,
    pub target: Option<i64>,
    pub color: Hsla,
    /// The stored colour, as the swatches compare it.
    pub color_hex: String,
    /// Deleted (restorable).
    pub deleted: bool,
    /// The initiative this one sits under, while that one is live.
    pub parent: Option<Uuid>,
    /// 0 none, then 1 (urgent) to 4 (low).
    pub priority: i64,
    /// Workspace labels.
    pub labels: Vec<Uuid>,
}

/// One posted status update of an initiative.
#[derive(Clone, Debug)]
pub struct InitiativeUpdateRow {
    pub id: Uuid,
    pub author: Uuid,
    /// 0 on track, 1 at risk, 2 off track.
    pub health: i64,
    pub body: String,
    pub at: i64,
}

/// Issue counts of one or several projects (canceled issues are out of scope).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub done: usize,
    pub started: usize,
    pub total: usize,
}

impl Scope {
    /// Add the counts of another project.
    pub fn add(&mut self, other: Scope) {
        self.done += other.done;
        self.started += other.started;
        self.total += other.total;
    }

    /// Completed fraction in `0.0..=1.0` (0 with nothing in scope).
    pub fn frac(&self) -> f32 {
        if self.total == 0 {
            0.
        } else {
            self.done as f32 / self.total as f32
        }
    }

    /// The completed fraction as a whole percentage.
    pub fn percent(&self) -> i64 {
        (self.frac() * 100.).round() as i64
    }
}

fn live(r: &Row) -> bool {
    matches!(r.get("archived_at"), Some(Value::Null) | None)
}

fn row_of(core: &ClientCore, r: &Row) -> InitiativeRow {
    let plan = core
        .pool
        .get(ModelKind::InitiativePlan, initiative_plan_id(r.id));
    let parent = plan
        .and_then(|p| p.id_field("parent_id"))
        .filter(|p| core.pool.get(ModelKind::Initiative, *p).is_some_and(live));
    InitiativeRow {
        parent,
        priority: plan.map_or(0, |p| p.int("priority")),
        labels: plan.map_or_else(Vec::new, |p| p.ids("label_ids").to_vec()),
        id: r.id,
        name: r.str("name").into(),
        summary: r.str("summary").into(),
        description: r.str("description").into(),
        status: r.int("status"),
        owner: r.id_field("owner_id"),
        target: r.get("target_date").and_then(Value::as_int),
        color: parse_hex(r.str("color")),
        color_hex: r.str("color").into(),
        deleted: !live(r),
    }
}

/// One initiative, deleted ones included.
pub fn initiative_row(core: &ClientCore, id: Uuid) -> Option<InitiativeRow> {
    core.pool
        .get(ModelKind::Initiative, id)
        .map(|r| row_of(core, r))
}

/// Live initiatives in list order: by status group, then target date (undated last), then name.
pub fn initiative_rows(core: &ClientCore) -> Vec<InitiativeRow> {
    let mut rows: Vec<InitiativeRow> = core
        .pool
        .all(ModelKind::Initiative)
        .filter(|r| live(r))
        .map(|r| row_of(core, r))
        .collect();
    let rank = |s: i64| INITIATIVE_STATUSES.iter().position(|x| *x == s);
    rows.sort_by_cached_key(|r| {
        (
            rank(r.status),
            r.target.unwrap_or(i64::MAX),
            r.name.to_lowercase(),
            r.id,
        )
    });
    rows
}

/// The live projects of an initiative, by name. Links to projects that are archived or gone do
/// not count.
pub fn initiative_project_ids(core: &ClientCore, initiative: Uuid) -> Vec<Uuid> {
    let mut v: Vec<(String, Uuid)> = core
        .pool
        .by_index(ModelKind::InitiativeProject, "initiative_id", initiative)
        .filter_map(|l| l.id_field("project_id"))
        .filter_map(|p| core.pool.get(ModelKind::Project, p))
        .filter(|p| live(p))
        .map(|p| (p.str("name").to_lowercase(), p.id))
        .collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// The live initiatives a project is part of, by name.
pub fn initiatives_of_project(core: &ClientCore, project: Uuid) -> Vec<InitiativeRow> {
    let mut v: Vec<InitiativeRow> = core
        .pool
        .by_index(ModelKind::InitiativeProject, "project_id", project)
        .filter_map(|l| l.id_field("initiative_id"))
        .filter_map(|i| core.pool.get(ModelKind::Initiative, i))
        .filter(|r| live(r))
        .map(|r| row_of(core, r))
        .collect();
    v.sort_by_cached_key(|r| (r.name.to_lowercase(), r.id));
    v
}

/// Newest-first updates of an initiative.
pub fn initiative_updates(core: &ClientCore, initiative: Uuid) -> Vec<InitiativeUpdateRow> {
    let mut v: Vec<InitiativeUpdateRow> = core
        .pool
        .by_index(ModelKind::InitiativeUpdate, "initiative_id", initiative)
        .map(|r| InitiativeUpdateRow {
            id: r.id,
            author: r.id_field("author_id").unwrap_or_default(),
            health: r.int("health"),
            body: r.str("body").into(),
            at: r.int("created_at"),
        })
        .collect();
    v.sort_by_key(|u| (std::cmp::Reverse(u.at), u.id));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolled_up_progress_adds_the_projects() {
        let mut all = Scope::default();
        assert_eq!((all.frac(), all.percent()), (0., 0));
        all.add(Scope {
            done: 1,
            started: 1,
            total: 2,
        });
        all.add(Scope {
            done: 0,
            started: 0,
            total: 4,
        });
        assert_eq!((all.done, all.started, all.total), (1, 1, 6));
        assert_eq!(all.percent(), 17);
    }

    #[test]
    fn every_status_has_a_name_and_a_place_in_the_list() {
        for s in INITIATIVE_PLANNED..=INITIATIVE_CANCELED {
            assert!(INITIATIVE_STATUSES.contains(&s));
        }
        assert_eq!(initiative_status(INITIATIVE_ACTIVE).0, "Active");
        assert_eq!(initiative_status(99).0, "Planned");
    }
}
