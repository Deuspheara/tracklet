//! Scene `default`: the generic Acme workspace (2 teams, 48 issues, 5 projects, 4 cycles) and the
//! base entities every Studio scene starts from. Mirrors no reference image.
//!
//! Owns: `base_workspace`, `Base`. Entry point: `base_workspace` (called by `build`).
//! Not allowed: Studio-specific edits (see `studio_list.rs` and siblings).
use super::builders::*;
use model::Entity as _;
use model::*;
use uuid::Uuid;

/// Tiny deterministic generator so fixtures never change between runs.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

const NAMES: [(&str, &str, &str); 8] = [
    ("Ada Lovelace", "ada@acme.test", "#5e6ad2"),
    ("Grace Hopper", "grace@acme.test", "#26b5ce"),
    ("Alan Turing", "alan@acme.test", "#f2994a"),
    ("Margaret Hamilton", "margaret@acme.test", "#4cb782"),
    ("Linus Torvalds", "linus@acme.test", "#eb5757"),
    ("Barbara Liskov", "barbara@acme.test", "#bb87fc"),
    ("Edsger Dijkstra", "edsger@acme.test", "#f2c94c"),
    ("Radia Perlman", "radia@acme.test", "#95a2b3"),
];

const TITLES: [&str; 40] = [
    "Sync stalls after reconnect on flaky network",
    "Add keyboard shortcut help overlay",
    "Board cards jitter while dragging between columns",
    "Inbox should group notifications by issue",
    "Speed up the first calendar load",
    "Command palette: nested pages for status changes",
    "Description editor loses cursor after remote edit",
    "Support markdown shortcuts in comments",
    "Cycle rollover should keep unfinished sub-issues",
    "Export issues to CSV",
    "Bulk action bar overlaps the last row",
    "Attachments: presigned upload progress",
    "Project detail: milestones tab",
    "Native notifications on macOS",
    "Label picker: create label inline",
    "Estimate picker with fibonacci scale",
    "Show assignee avatars in board cards",
    "Fix tooltip delay on icon buttons",
    "Saved views: share with team",
    "Workspace switcher in the sidebar header",
    "Dark theme: raise contrast of tertiary text",
    "Truncate long titles with an ellipsis",
    "Peek preview with Space",
    "Group by assignee in list view",
    "Offline banner never clears",
    "Add relations: blocks / blocked by",
    "Rich text: bullet and numbered lists",
    "Presence cursors in the description",
    "Compaction job leaves orphaned snapshots",
    "Server group commit for queued transactions",
    "OTLP traces for every transaction",
    "First paint under 150 ms",
    "Scroll the 10k list at 120 Hz",
    "Settings: members and invitations",
    "Create issue modal remembers last team",
    "Triage agent labels new issues",
    "Magic link login email template",
    "Onboarding: create first team",
    "Context menu: copy git branch name",
    "Archive completed issues after 30 days",
];

/// Ids produced by `base_workspace` for the scene builders.
pub(super) struct Base {
    pub(super) ws: Uuid,
    pub(super) eng: Uuid,
    pub(super) des: Uuid,
    pub(super) me: Uuid,
    pub(super) users: Vec<Uuid>,
    pub(super) states: Vec<Vec<Uuid>>,
    pub(super) labels: Vec<Uuid>,
    pub(super) projects: Vec<Uuid>,
}

/// Fill `rows` with the generic workspace; `studio` drops the two extra projects.
pub(super) fn base_workspace(rows: &mut Vec<Row>, studio: bool) -> Base {
    let (ws, eng, des, me) = (id(1), id(2), id(3), id(10));
    let mut add = |model: ModelKind, rid: Uuid, fields: Fields, groups: Vec<Uuid>| {
        let mut r = Row::new(model, rid, fields);
        r.groups = groups;
        rows.push(r);
    };
    add(
        ModelKind::Workspace,
        ws,
        Workspace {
            id: ws,
            name: "Acme".into(),
            slug: "acme".into(),
            created_at: FIXED_NOW_MS - 400 * DAY,
        }
        .to_fields(),
        vec![ws],
    );
    for (t, name, key) in [(eng, "Engineering", "ENG"), (des, "Design", "DES")] {
        add(
            ModelKind::Team,
            t,
            Team {
                id: t,
                name: name.into(),
                key: key.into(),
                created_at: 0,
            }
            .to_fields(),
            vec![t],
        );
    }
    let mut users = vec![];
    for (i, (n, e, c)) in NAMES.iter().enumerate() {
        let uid = if i == 0 { me } else { id(10 + i as u128) };
        users.push(uid);
        add(
            ModelKind::User,
            uid,
            User {
                id: uid,
                name: (*n).into(),
                email: (*e).into(),
                color: (*c).into(),
                kind: 0,
                created_at: 0,
            }
            .to_fields(),
            vec![ws],
        );
    }
    let triage = id(30);
    users.push(triage);
    add(
        ModelKind::User,
        triage,
        User {
            id: triage,
            name: "Triage Bot".into(),
            email: "triage@acme.test".into(),
            color: "#8a8f98".into(),
            kind: 1,
            created_at: 0,
        }
        .to_fields(),
        vec![ws],
    );
    // Workflow states per team.
    let defs = [
        ("Backlog", 0, "#bec2c8"),
        ("Todo", 1, "#e2e2e2"),
        ("In Progress", 2, "#f2c94c"),
        ("In Review", 2, "#f2c94c"),
        ("Done", 3, "#5e6ad2"),
        ("Canceled", 4, "#95a2b3"),
    ];
    let keys = fracindex::spread(defs.len());
    let mut states: Vec<Vec<Uuid>> = vec![vec![], vec![]];
    for (ti, team) in [eng, des].iter().enumerate() {
        for (i, (n, k, c)) in defs.iter().enumerate() {
            let sid = id(100 + (ti * 10 + i) as u128);
            states[ti].push(sid);
            add(
                ModelKind::WorkflowState,
                sid,
                WorkflowState {
                    id: sid,
                    team_id: *team,
                    name: (*n).into(),
                    kind: *k,
                    position: keys[i].clone(),
                    color: (*c).into(),
                }
                .to_fields(),
                vec![*team],
            );
        }
    }
    let label_defs = [
        ("Bug", "#eb5757"),
        ("Feature", "#bb87fc"),
        ("Improvement", "#4ea7fc"),
        ("Sync", "#26b5ce"),
        ("Design", "#f2994a"),
        ("Performance", "#4cb782"),
    ];
    let mut labels = vec![];
    for (i, (n, c)) in label_defs.iter().enumerate() {
        let lid = id(200 + i as u128);
        labels.push(lid);
        add(
            ModelKind::Label,
            lid,
            Label {
                id: lid,
                team_id: None,
                name: (*n).into(),
                color: (*c).into(),
            }
            .to_fields(),
            vec![ws],
        );
    }
    let day = FIXED_NOW_MS / DAY;
    let mut projects = vec![];
    // (name, colour, state, summary, start offset, target offset); the last two are only in the
    // generic workspace (the ref fixtures show exactly three projects).
    let mut project_defs: Vec<(&str, &str, i64, &str, i64, i64)> = vec![
        (
            "Realtime sync",
            "#5e6ad2",
            1,
            "Sub-50 ms propagation of every edit",
            -30,
            14,
        ),
        (
            "Desktop app",
            "#26b5ce",
            1,
            "Native GPUI client for macOS",
            -30,
            35,
        ),
        (
            "Public API",
            "#f2994a",
            0,
            "REST and MCP endpoints for agents",
            -30,
            56,
        ),
    ];
    if !studio {
        project_defs.push((
            "Mobile app",
            "#4cb782",
            2,
            "iOS companion with offline mode",
            -120,
            -10,
        ));
        project_defs.push((
            "Legacy import",
            "#8a8f98",
            3,
            "Importer for the old tracker",
            -90,
            -40,
        ));
    }
    for (i, (n, c, st, summary, s0, t0)) in project_defs.iter().enumerate() {
        let pid = id(300 + i as u128);
        projects.push(pid);
        add(
            ModelKind::Project,
            pid,
            Project {
                id: pid,
                name: (*n).into(),
                summary: (*summary).into(),
                state: *st,
                lead_id: Some(users[i % 3]),
                start_date: Some(day + s0),
                target_date: Some(day + t0),
                color: (*c).into(),
                archived_at: None,
            }
            .to_fields(),
            vec![ws],
        );
    }
    let mut cycles = vec![];
    // Current (24), upcoming (25, 26) and past (23); days, end inclusive. `cycles[0]` is current.
    for (i, (n, a, b)) in [
        (24i64, -5i64, 8i64),
        (25, 9, 22),
        (23, -19, -6),
        (26, 23, 36),
    ]
    .into_iter()
    .enumerate()
    {
        let cid = id(400 + i as u128);
        cycles.push(cid);
        add(
            ModelKind::Cycle,
            cid,
            Cycle {
                id: cid,
                team_id: eng,
                number: n,
                name: format!("Cycle {n}"),
                starts_at: day + a,
                ends_at: day + b,
            }
            .to_fields(),
            vec![eng],
        );
    }
    // Issues.
    let n_issues = 48;
    let ikeys = fracindex::spread(n_issues);
    let mut rng = Lcg(42);
    let mut issue_ids = vec![];
    let mut counters = [0i64; 2];
    for i in 0..n_issues {
        let ti = if i % 5 == 4 { 1 } else { 0 };
        let team = [eng, des][ti];
        counters[ti] += 1;
        let iid = id(1000 + i as u128);
        issue_ids.push(iid);
        let st = states[ti][[1, 2, 2, 0, 1, 3, 4, 3, 1, 0, 2, 5][rng.pick(12)]];
        let assignee = if rng.pick(5) == 0 {
            None
        } else {
            Some(users[rng.pick(NAMES.len())])
        };
        let mut lids = vec![];
        if rng.pick(3) != 0 {
            lids.push(labels[rng.pick(labels.len())]);
        }
        if rng.pick(6) == 0 {
            lids.push(labels[rng.pick(labels.len())]);
            lids.dedup();
        }
        let issue = Issue {
            id: iid,
            team_id: team,
            number: counters[ti] + 100,
            title: TITLES[i % TITLES.len()].into(),
            description: LoroBytes(richtext::from_plain(
                "Steps to reproduce:\n1. Open the app offline\n2. Edit a few issues\n3. Reconnect and watch the sync indicator",
            )),
            state_id: st,
            priority: [0, 1, 2, 3, 4, 3, 2, 0][rng.pick(8)],
            assignee_id: assignee,
            delegate_agent_id: None,
            label_ids: lids,
            estimate: if rng.pick(2) == 0 {
                Some([1, 2, 3, 5][rng.pick(4)])
            } else {
                None
            },
            due_date: if rng.pick(4) == 0 {
                Some(day - 3 + rng.pick(20) as i64)
            } else {
                None
            },
            parent_id: None,
            project_id: if rng.pick(2) == 0 {
                Some(projects[rng.pick(3)])
            } else {
                None
            },
            cycle_id: if ti == 0 && rng.pick(2) == 0 {
                Some(match i % 6 {
                    0 => cycles[2],
                    3 => cycles[1],
                    _ => cycles[0],
                })
            } else {
                None
            },
            sort_key: ikeys[i].clone(),
            creator_id: users[rng.pick(NAMES.len())],
            created_at: FIXED_NOW_MS - (rng.pick(60) as i64 + 1) * DAY,
            archived_at: None,
        };
        add(ModelKind::Issue, iid, issue.to_fields(), vec![team]);
    }
    // Comments on the first issues.
    for (i, text) in [
        "I can reproduce this on the latest build.",
        "Looks like the outbox is replayed before the handshake completes. Checking.",
        "Fixed in the rebase step; added a simulation seed for it.",
    ]
    .iter()
    .enumerate()
    {
        let cid = id(2000 + i as u128);
        add(
            ModelKind::Comment,
            cid,
            Comment {
                id: cid,
                team_id: eng,
                issue_id: issue_ids[0],
                author_id: users[i + 1],
                body: LoroBytes(richtext::from_plain(text)),
                parent_id: None,
                created_at: FIXED_NOW_MS - (3 - i as i64) * 3_600_000 * 5,
            }
            .to_fields(),
            vec![eng],
        );
    }
    // Notifications for me.
    for i in 0..6 {
        let nid = id(3000 + i as u128);
        add(
            ModelKind::Notification,
            nid,
            Notification {
                id: nid,
                user_id: me,
                kind: (i % 3) as i64,
                issue_id: Some(issue_ids[i * 3]),
                actor_id: users[1 + i % 5],
                read_at: if i > 2 { Some(FIXED_NOW_MS) } else { None },
                created_at: FIXED_NOW_MS - (i as i64 + 1) * 3_000_000,
            }
            .to_fields(),
            vec![me],
        );
    }
    Base {
        ws,
        eng,
        des,
        me,
        users,
        states,
        labels,
        projects,
    }
}
