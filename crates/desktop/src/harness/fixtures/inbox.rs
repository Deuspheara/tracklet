//! Scenes `inbox-ref`, `inbox-detail-dark-pane`, `inbox-*`: the inbox with an issue open beside it.
//!
//! Owns: `inbox_ref`.
use super::builders::*;
use model::Entity as _;
use model::*;
use uuid::Uuid;

/// Inbox refs (`inbox-*.png`, `detail-dark-inbox-pane.png`): five notifications from `noorali` (second
/// user) over HBR-9, HBR-18, HBR-13 (completed, unread), a reminder and a read comment on HBR-5.
pub(super) fn inbox_ref(rows: &mut Vec<Row>, k: &Ids) {
    use ModelKind as M;
    let iid = |n: i64| {
        if n == 5 {
            id(1000)
        } else {
            id(1100 + n as u128)
        }
    };
    rows.retain(|r| r.model != M::Notification);
    // HBR-18 is only in the board dataset: clone HBR-9 under its number and title.
    if !rows.iter().any(|r| r.model == M::Issue && r.id == iid(18))
        && let Some(mut r) = rows
            .iter()
            .find(|r| r.model == M::Issue && r.id == iid(9))
            .cloned()
    {
        r.id = iid(18);
        r.fields.insert("number".into(), Value::Int(18));
        rows.push(r);
    }
    for (n, title) in [
        (9, "Implement the opening hours timeline"),
        (13, "Ship the beta phone apps (iOS and Android)"),
        (18, "Embed outside calendars (maps, forms and more)"),
    ] {
        set(rows, M::Issue, iid(n), "title", Value::Str(title.into()));
    }
    // (number, priority, project idx, label name, description)
    let lab = |rows: &[Row], n: &str| {
        rows.iter()
            .find(|r| r.model == M::Label && r.str("name") == n)
            .map(|r| r.id)
            .unwrap_or_default()
    };
    let (bug, imp) = (lab(rows, "Bug"), lab(rows, "Improvement"));
    let details: [(i64, i64, usize, Vec<Uuid>, &str); 3] = [
        (
            9,
            3,
            1,
            vec![bug],
            "Show the opening hours of each room across the day on a timeline that scrolls sideways.",
        ),
        (
            18,
            4,
            0,
            vec![imp],
            "Let venues show live content from their other calendars directly on a booking page",
        ),
        (
            13,
            4,
            1,
            vec![bug, imp],
            "Give a first group of venues the phone apps and gather findings.",
        ),
    ];
    for (n, prio, proj, labs, text) in details {
        let rid = iid(n);
        set(rows, M::Issue, rid, "priority", Value::Int(prio));
        set(
            rows,
            M::Issue,
            rid,
            "project_id",
            Value::Id(k.projects[proj]),
        );
        set(rows, M::Issue, rid, "label_ids", Value::Ids(labs));
        set(rows, M::Issue, rid, "assignee_id", Value::Id(k.me));
        set(
            rows,
            M::Issue,
            rid,
            "created_at",
            Value::Int(FIXED_NOW_MS - 3 * 3_600_000),
        );
        set(
            rows,
            M::Issue,
            rid,
            "description",
            Value::Bytes(richtext::from_plain(text)),
        );
    }
    set(
        rows,
        M::User,
        k.users[1],
        "name",
        Value::Str("noorali".into()),
    );
    // Done glyph + states for the notified issues (HBR-18 and HBR-13 In Progress -> Done, HBR-9 Todo -> Done).
    for (n, prio) in [(9, 3), (18, 4), (13, 4)] {
        set(rows, M::Issue, iid(n), "state_id", Value::Id(k.states[4]));
        set(rows, M::Issue, iid(n), "priority", Value::Int(prio));
    }
    // Reminder target: a hidden issue so the notification has a title.
    if let Some(mut r) = rows
        .iter()
        .find(|r| r.model == M::Issue && r.id == iid(3))
        .cloned()
    {
        r.id = id(1500);
        r.fields.insert("number".into(), Value::Int(21));
        r.fields.insert(
            "title".into(),
            Value::Str("Live occupancy board (copy)".into()),
        );
        r.fields
            .insert("archived_at".into(), Value::Int(FIXED_NOW_MS));
        rows.push(r);
    }
    let mut push = |model: ModelKind, rid: Uuid, f: Fields| {
        let mut r = Row::new(model, rid, f);
        r.groups = vec![if model == M::Notification {
            k.me
        } else {
            k.eng
        }];
        rows.push(r);
    };
    for (i, (n, from, ago)) in [(9, 1, 2), (18, 2, 2), (13, 2, 2)].into_iter().enumerate() {
        let hid = id(2700 + i as u128);
        push(
            M::IssueHistory,
            hid,
            IssueHistory {
                id: hid,
                team_id: k.eng,
                issue_id: iid(n),
                actor_id: k.users[1],
                field: "state_id".into(),
                from_value: Some(k.states[from].to_string()),
                to_value: Some(k.states[4].to_string()),
                created_at: FIXED_NOW_MS - ago * 3_600_000,
            }
            .to_fields(),
        );
    }
    let cid = id(2800);
    push(
        M::Comment,
        cid,
        Comment {
            id: cid,
            team_id: k.eng,
            issue_id: iid(5),
            author_id: k.users[1],
            body: LoroBytes(richtext::from_plain("The route map needs another look")),
            parent_id: None,
            created_at: FIXED_NOW_MS - 22 * 3_600_000,
        }
        .to_fields(),
    );
    // (issue, kind, unread, hours ago): kinds 5 completed, 4 reminder, 3 comment.
    let list: [(Uuid, i64, bool, i64); 5] = [
        (iid(9), 5, true, 2),
        (iid(18), 5, true, 2),
        (iid(13), 5, true, 2),
        (id(1500), 4, true, 2),
        (iid(5), 3, false, 22),
    ];
    for (i, (issue, kind, unread, hours)) in list.into_iter().enumerate() {
        let nid = id(3100 + i as u128);
        push(
            M::Notification,
            nid,
            Notification {
                id: nid,
                user_id: k.me,
                kind,
                issue_id: Some(issue),
                actor_id: k.users[1],
                read_at: (!unread).then_some(FIXED_NOW_MS),
                // Stagger by a minute so the order is stable.
                created_at: FIXED_NOW_MS - hours * 3_600_000 - i as i64 * 60_000,
            }
            .to_fields(),
        );
    }
}
