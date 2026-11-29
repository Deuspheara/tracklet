//! Scenes `board-ref`, `board-light-4col`: a board with four columns.
//!
//! Owns: `board_ref`.
use super::builders::*;
use model::*;
use uuid::Uuid;

/// Board ref (`board-light-4col.png`): Backlog 1 / Todo 4 / In Progress 7 / Done 7, HBR-6 a sub-issue
/// of HBR-5, HBR-5 due today with 1 of 2 sub-issues done.
pub(super) fn board_ref(rows: &mut Vec<Row>, k: &Ids) {
    use ModelKind as M;
    let day = FIXED_NOW_MS / DAY;
    let iid = |n: i64| {
        if n == 5 {
            id(1000)
        } else {
            id(1100 + n as u128)
        }
    };
    // Issue 18 does not exist in the list dataset: clone HBR-4 and retitle.
    if let Some(src) = rows
        .iter()
        .find(|r| r.model == M::Issue && r.id == iid(4))
        .cloned()
    {
        let mut r = src;
        r.id = iid(18);
        r.fields.insert("number".into(), Value::Int(18));
        r.fields.insert(
            "title".into(),
            Value::Str("Embed outside calendars (maps, forms and more)".into()),
        );
        rows.push(r);
    }
    let label = |rows: &[Row], n: &str| {
        rows.iter()
            .find(|r| r.model == M::Label && r.str("name") == n)
            .map(|r| r.id)
            .unwrap_or_default()
    };
    let (bug, feat, imp) = (
        label(rows, "Bug"),
        label(rows, "Feature"),
        label(rows, "Improvement"),
    );
    // (number, state idx, priority, project idx, labels, assignee idx, parent, due offset)
    type B = (
        i64,
        usize,
        i64,
        Option<usize>,
        Vec<Uuid>,
        Option<usize>,
        Option<i64>,
        Option<i64>,
    );
    let table: Vec<B> = vec![
        (3, 0, 0, None, vec![], None, None, None),
        (6, 1, 4, Some(2), vec![feat], Some(5), Some(5), None),
        (5, 1, 4, Some(2), vec![bug], Some(0), None, Some(0)),
        (9, 1, 4, Some(1), vec![bug], Some(0), None, None),
        (14, 1, 4, Some(1), vec![imp], Some(0), None, None),
        (10, 2, 4, Some(1), vec![bug, feat, imp], Some(4), None, None),
        (18, 2, 4, Some(0), vec![imp], Some(0), None, None),
        (17, 2, 4, Some(0), vec![bug], Some(4), None, None),
        (13, 2, 3, Some(1), vec![bug, imp], Some(4), None, None),
        (15, 2, 1, Some(0), vec![bug], Some(0), None, None),
        (12, 2, 1, Some(1), vec![feat, imp], Some(0), None, None),
        (20, 2, 1, Some(0), vec![imp], Some(0), None, None),
        (2, 4, 0, None, vec![], Some(1), None, None),
        (1, 4, 0, None, vec![], Some(1), None, None),
        (16, 4, 4, Some(0), vec![imp], Some(1), Some(5), None),
        (7, 4, 4, Some(2), vec![imp], Some(1), None, None),
        (11, 4, 3, Some(1), vec![imp], Some(1), None, None),
        (19, 4, 3, Some(0), vec![feat], Some(1), None, None),
        (8, 4, 1, Some(2), vec![imp], Some(1), None, None),
    ];
    // The ref board has no In Review column.
    rows.retain(|r| !(r.model == M::WorkflowState && r.str("name") == "In Review"));
    let keys = fracindex::spread(table.len());
    for (i, (n, st, prio, proj, labs, asg, parent, due)) in table.into_iter().enumerate() {
        let rid = iid(n);
        set(rows, M::Issue, rid, "state_id", Value::Id(k.states[st]));
        set(rows, M::Issue, rid, "priority", Value::Int(prio));
        set(rows, M::Issue, rid, "sort_key", Value::Str(keys[i].clone()));
        set(
            rows,
            M::Issue,
            rid,
            "project_id",
            proj.map_or(Value::Null, |p| Value::Id(k.projects[p])),
        );
        set(rows, M::Issue, rid, "label_ids", Value::Ids(labs));
        set(
            rows,
            M::Issue,
            rid,
            "assignee_id",
            asg.map_or(Value::Null, |a| Value::Id(k.users[a])),
        );
        set(
            rows,
            M::Issue,
            rid,
            "parent_id",
            parent.map_or(Value::Null, |p| Value::Id(iid(p))),
        );
        set(
            rows,
            M::Issue,
            rid,
            "due_date",
            due.map_or(Value::Null, |d| Value::Int(day + d)),
        );
    }
    for (n, title) in [
        (9, "Implement the opening hours timeline"),
        (13, "Ship the beta phone apps (iOS and Android)"),
    ] {
        set(rows, M::Issue, iid(n), "title", Value::Str(title.into()));
    }
}
