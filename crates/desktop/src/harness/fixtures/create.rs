//! Scenes `create-dark`, `create-ref`, `picker-status*`: the new-issue dialog and its pickers.
//!
//! Owns: `create_ref`, `picker_status_ref`.
use super::builders::*;
use model::Entity as _;
use model::*;
use uuid::Uuid;

/// Create-modal refs: the backdrop is the Active tab with nothing active (empty state), a sidebar
/// without Favorites (no projects) and no Inbox badge (no notifications).
pub(super) fn create_ref(rows: &mut Vec<Row>, k: &Ids) {
    use ModelKind as M;
    let done = k.states[4];
    let backlog = k.states[0];
    for (i, r) in rows.iter_mut().filter(|r| r.model == M::Issue).enumerate() {
        let st = r.id_field("state_id");
        if st == Some(k.states[1]) || st == Some(k.states[2]) || st == Some(k.states[3]) {
            r.fields.insert(
                "state_id".into(),
                Value::Id(if i % 3 == 0 { backlog } else { done }),
            );
        }
    }
    rows.retain(|r| !matches!(r.model, M::Project | M::Notification));
}

/// `picker-status-light.png`: only the Todo group (HBR-1..4: no priority, due Jul 21, unassigned);
/// status set Backlog, Todo, In Progress, Done, Canceled, Duplicate; no projects/notifications.
pub(super) fn picker_status_ref(rows: &mut Vec<Row>, k: &Ids) {
    use ModelKind as M;
    let keep: Vec<Uuid> = (1..=4).map(|n| id(1100 + n as u128)).collect();
    rows.retain(|r| {
        !matches!(
            r.model,
            M::Project | M::Notification | M::Comment | M::IssueHistory | M::Attachment
        ) && (r.model != M::Issue || keep.contains(&r.id))
            && !(r.model == M::WorkflowState
                && r.id_field("team_id") == Some(k.eng)
                && r.str("name") == "In Review")
    });
    let day = FIXED_NOW_MS / DAY;
    for (i, rid) in keep.iter().enumerate() {
        set(rows, M::Issue, *rid, "state_id", Value::Id(k.states[1]));
        set(rows, M::Issue, *rid, "priority", Value::Int(0));
        set(rows, M::Issue, *rid, "assignee_id", Value::Null);
        set(rows, M::Issue, *rid, "label_ids", Value::Ids(vec![]));
        set(rows, M::Issue, *rid, "project_id", Value::Null);
        set(rows, M::Issue, *rid, "parent_id", Value::Null);
        set(rows, M::Issue, *rid, "due_date", Value::Int(day + 35));
        set(
            rows,
            M::Issue,
            *rid,
            "sort_key",
            Value::Str(format!("a{i}")),
        );
    }
    let dup = id(190);
    let mut r = Row::new(
        M::WorkflowState,
        dup,
        WorkflowState {
            id: dup,
            team_id: k.eng,
            name: "Duplicate".into(),
            kind: 4,
            position: "z".into(),
            color: "#95a2b3".into(),
        }
        .to_fields(),
    );
    r.groups = vec![k.eng];
    rows.push(r);
}
