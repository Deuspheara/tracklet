//! Initiatives of the generic workspace: one active with two projects and updates, one planned,
//! one completed.
//!
//! Owns: `add_initiatives` (part of scene `default`). Not allowed: other entities.
use super::builders::{DAY, FIXED_NOW_MS, id};
use super::default::Base;
use model::Entity as _;
use model::*;

/// (name, colour, status, summary, owner index, target offset in days, project indices)
type Spec = (
    &'static str,
    &'static str,
    i64,
    &'static str,
    Option<usize>,
    Option<i64>,
    &'static [usize],
);

const SPECS: [Spec; 3] = [
    (
        "Offline-first launch",
        "#26b5ce",
        INITIATIVE_ACTIVE,
        "Every client keeps working without a network",
        Some(0),
        Some(40),
        &[0, 1],
    ),
    (
        "Open platform",
        "#bb87fc",
        INITIATIVE_PLANNED,
        "Agents and scripts can do what the app does",
        Some(2),
        Some(120),
        &[2],
    ),
    (
        "Team pilot",
        "#4cb782",
        INITIATIVE_COMPLETED,
        "Ten people run their week in Tracklet",
        None,
        Some(-20),
        &[3],
    ),
];

pub(super) fn add_initiatives(rows: &mut Vec<Row>, base: &Base) {
    let day = FIXED_NOW_MS / DAY;
    let mut add = |kind, rid, fields| {
        let mut row = Row::new(kind, rid, fields);
        row.groups = vec![base.ws];
        rows.push(row);
    };
    for (i, (name, color, status, summary, owner, target, projects)) in
        SPECS.into_iter().enumerate()
    {
        let iid = id(5000 + i as u128);
        let initiative = Initiative {
            id: iid,
            name: name.into(),
            summary: summary.into(),
            description: if i == 0 {
                "Edits are applied locally in the same frame and converge later.\n\
                 Done when a week of work on a train needs no workaround."
                    .into()
            } else {
                String::new()
            },
            status,
            owner_id: owner.map(|o| base.users[o]),
            target_date: target.map(|t| day + t),
            color: color.into(),
            created_at: FIXED_NOW_MS - 60 * DAY,
            archived_at: None,
        };
        add(ModelKind::Initiative, iid, initiative.to_fields());
        for p in projects.iter().filter_map(|p| base.projects.get(*p)) {
            let link = InitiativeProject {
                id: initiative_project_id(iid, *p),
                initiative_id: iid,
                project_id: *p,
            };
            add(ModelKind::InitiativeProject, link.id, link.to_fields());
        }
    }
    for (i, (health, author, hours, body)) in [
        (
            1,
            0,
            20,
            "Conflict handling took longer than planned. The desktop app is on track.",
        ),
        (0, 1, 24 * 12, "Both projects started; scope is agreed."),
    ]
    .into_iter()
    .enumerate()
    {
        let update = InitiativeUpdate {
            id: id(5100 + i as u128),
            initiative_id: id(5000),
            author_id: base.users[author],
            health,
            body: body.into(),
            created_at: FIXED_NOW_MS - hours * 3_600_000,
        };
        add(ModelKind::InitiativeUpdate, update.id, update.to_fields());
    }
}
