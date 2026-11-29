//! Scene `stress`: the generic workspace plus worst-case content for the layout QA sweep: very long
//! titles, a 40-line description, 30 comments, many sub-issues and labels on ENG-100 (issue id
//! 1000), 150 extra board cards, 200 notifications, a project with a long name and many
//! milestones/updates, long cycle/team/user names.
//!
//! Owns: `stress`. Entry point: `stress` (called by `build` when the fixture is `stress`).
//! Not allowed: Studio-specific edits.
use super::builders::*;
use super::default::Base;
use model::Entity as _;
use model::*;
use uuid::Uuid;

const LONG: &str = "Investigate why the synchronisation outbox replays queued transactions before the websocket handshake has completed on flaky cellular networks";
const WORDS: [&str; 8] = [
    "Reconcile",
    "outbox",
    "replay",
    "ordering",
    "after",
    "reconnect",
    "with",
    "pending-transactions-that-never-flush-until-restart",
];

fn long_title(i: usize) -> String {
    let n = 4 + i % 20;
    (0..n)
        .map(|k| WORDS[(i + k) % WORDS.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

/// Rewrite the default workspace rows into the stress workspace.
pub(super) fn stress(rows: &mut Vec<Row>, k: &Base) {
    use ModelKind as M;
    let day = FIXED_NOW_MS / DAY;
    let eng_states = &k.states[0];
    let (project, cycle) = (k.projects[1], id(400));
    set(
        rows,
        M::Team,
        k.des,
        "name",
        Value::Str("Design systems, brand and research experience".into()),
    );
    set(
        rows,
        M::User,
        k.users[3],
        "name",
        Value::Str("Maximilian Alexander von Hohenzollern-Sigmaringen".into()),
    );
    set(
        rows,
        M::Cycle,
        cycle,
        "name",
        Value::Str("Reliability hardening sprint for the offline-first sync engine".into()),
    );
    for (pi, p) in k.projects.iter().enumerate() {
        let name =
            format!("Offline-first synchronisation engine rewrite and hardening programme {pi}");
        set(rows, M::Project, *p, "name", Value::Str(name));
        set(rows, M::Project, *p, "summary", Value::Str(LONG.into()));
    }

    // Many long-named labels.
    let mut label_ids = k.labels.clone();
    for i in 0..10 {
        let lid = id(600 + i as u128);
        label_ids.push(lid);
        let mut r = Row::new(
            M::Label,
            lid,
            Label {
                id: lid,
                team_id: None,
                name: format!("Customer-reported regression area {i}"),
                color: "#8a8f98".into(),
            }
            .to_fields(),
        );
        r.groups = vec![k.ws];
        rows.push(r);
    }

    // ENG-100 (id 1000): the stress issue.
    set(
        rows,
        M::Issue,
        id(1000),
        "title",
        Value::Str(format!("{LONG}. {LONG}")),
    );
    let desc = (1..=40)
        .map(|i| format!("{i}. Steps to reproduce number {i}: open the app offline, edit a few issues, reconnect and watch the sync indicator while the queue drains slowly, https://example.com/a/very/long/unbroken/url/that/never/wraps/{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    set(
        rows,
        M::Issue,
        id(1000),
        "description",
        Value::Bytes(richtext::from_plain(&desc)),
    );
    set(
        rows,
        M::Issue,
        id(1000),
        "label_ids",
        Value::Ids(label_ids.clone()),
    );
    set(rows, M::Issue, id(1000), "project_id", Value::Id(project));
    for i in 1..=14u128 {
        set(
            rows,
            M::Issue,
            id(1000 + i),
            "parent_id",
            Value::Id(id(1000)),
        );
    }
    for i in 0..30u128 {
        let cid = id(7000 + i);
        let body = format!(
            "Comment {i}: {}",
            if i % 3 == 0 {
                LONG
            } else {
                "Looks right, merging."
            }
        );
        let mut r = Row::new(
            M::Comment,
            cid,
            Comment {
                id: cid,
                team_id: k.eng,
                issue_id: id(1000),
                author_id: k.users[1 + (i as usize) % 4],
                body: LoroBytes(richtext::from_plain(&body)),
                parent_id: None,
                created_at: FIXED_NOW_MS - (40 - i as i64) * 3_600_000,
            }
            .to_fields(),
        );
        r.groups = vec![k.eng];
        rows.push(r);
    }

    // Project issues, milestones and updates.
    let keys = fracindex::spread(150);
    for i in 0..40u128 {
        set(
            rows,
            M::Issue,
            id(1001 + i),
            "project_id",
            Value::Id(project),
        );
    }
    for (pi, project) in k.projects.iter().copied().enumerate() {
        for (i, key) in keys.iter().enumerate().take(8) {
            let mid = id(7500 + (pi * 100 + i) as u128);
            let mut r = Row::new(
                M::Milestone,
                mid,
                Milestone {
                    id: mid,
                    project_id: project,
                    name: format!("Milestone {i}: {}", long_title(i + 3)),
                    description: Some(LONG.into()),
                    target_date: Some(day + 10 * i as i64 - 20),
                    sort_key: key.clone(),
                    completed_at: (i < 2).then_some(FIXED_NOW_MS),
                }
                .to_fields(),
            );
            r.groups = vec![k.ws];
            rows.push(r);
        }
        for i in 0..6usize {
            let uid = id(7600 + (pi * 100 + i) as u128);
            let mut r = Row::new(
                M::ProjectUpdate,
                uid,
                ProjectUpdate {
                    id: uid,
                    project_id: project,
                    author_id: k.users[i % 4],
                    health: (i % 3) as i64,
                    body: format!("{LONG}. {LONG}. {LONG}"),
                    created_at: FIXED_NOW_MS - (i as i64 + 1) * 40 * 3_600_000,
                }
                .to_fields(),
            );
            r.groups = vec![k.ws];
            rows.push(r);
        }
    }

    // Board / list: 150 extra ENG cards with long titles across all states.
    for i in 0..150usize {
        let iid = id(8000 + i as u128);
        let issue = Issue {
            id: iid,
            team_id: k.eng,
            number: 500 + i as i64,
            title: long_title(i),
            description: LoroBytes(richtext::from_plain("")),
            state_id: eng_states[i % eng_states.len()],
            priority: (i % 5) as i64,
            assignee_id: (i % 4 != 0).then(|| k.users[i % 6]),
            delegate_agent_id: None,
            label_ids: label_ids
                .iter()
                .skip(i % 5)
                .take(1 + i % 4)
                .copied()
                .collect(),
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: (i % 3 == 0).then_some(project),
            cycle_id: (i % 2 == 0).then_some(cycle),
            sort_key: keys[i].clone(),
            creator_id: k.users[0],
            created_at: FIXED_NOW_MS - i as i64 * 3_600_000,
            archived_at: None,
        };
        let mut r = Row::new(M::Issue, iid, issue.to_fields());
        r.groups = vec![k.eng];
        rows.push(r);
    }

    // 200 notifications.
    rows.retain(|r| r.model != M::Notification);
    for i in 0..200usize {
        let nid: Uuid = id(9000 + i as u128);
        let mut r = Row::new(
            M::Notification,
            nid,
            Notification {
                id: nid,
                user_id: k.me,
                kind: (i % 3) as i64,
                issue_id: Some(if i % 2 == 0 {
                    id(1000)
                } else {
                    id(8000 + (i % 150) as u128)
                }),
                actor_id: k.users[1 + i % 5],
                read_at: (i % 4 == 0).then_some(FIXED_NOW_MS),
                created_at: FIXED_NOW_MS - i as i64 * 600_000,
            }
            .to_fields(),
        );
        r.groups = vec![k.me];
        rows.push(r);
    }
}
