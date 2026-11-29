//! Scenes `list-*`, `filter-*`, `display-*`, `picker-*`, `search-*`, `states-*` and the base of every
//! studio scene: workspace "Harbor Studio" (team HBR), 19 issues.
//!
//! Owns: `studio`. Delegates HBR-5 attachments/activity and the inbox to `studio_detail`.
use super::builders::*;
use model::Entity as _;
use model::*;

/// In Progress 5 / Todo 3 / Backlog 1 / Done 10, HBR-5 with attachment, sub-issues and activity.
/// Sections and events with no model of their own use the closest entities.
pub(super) fn studio(rows: &mut Vec<Row>, k: &Ids) {
    use ModelKind as M;
    // Single team "Harbor Studio" (HBR); drop the second team, cycles, issues and their satellites.
    rows.retain(|r| {
        !matches!(
            r.model,
            M::Issue | M::Comment | M::Notification | M::Cycle | M::IssueHistory | M::Attachment
        ) && !r.groups.contains(&k.des)
            && r.id != k.des
    });
    rows.retain(|r| {
        r.model != M::Label || ["Bug", "Feature", "Improvement"].contains(&r.str("name"))
    });
    let label = |n: &str| {
        rows.iter()
            .find(|r| r.model == M::Label && r.str("name") == n)
            .map(|r| r.id)
            .unwrap_or_default()
    };
    let lab = [label("Bug"), label("Feature"), label("Improvement")];
    // The Bug label's dot.
    set(
        rows,
        M::Label,
        lab[0],
        "color",
        Value::Str("#ef4d52".into()),
    );
    let _ = k.labels;
    set(
        rows,
        M::Workspace,
        id(1),
        "name",
        Value::Str("Harbor Studio".into()),
    );
    set(
        rows,
        M::Workspace,
        id(1),
        "slug",
        Value::Str("harbor".into()),
    );
    set(
        rows,
        M::Team,
        k.eng,
        "name",
        Value::Str("Harbor Studio".into()),
    );
    set(rows, M::Team, k.eng, "key", Value::Str("HBR".into()));
    set(rows, M::User, k.me, "name", Value::Str("robinsato".into()));
    set(
        rows,
        M::User,
        k.me,
        "email",
        Value::Str("robin@harbor.test".into()),
    );
    for (i, (n, c)) in [
        ("Harbormap", "#f4b6c2"),
        ("Cedar", "#f2c94c"),
        ("Tidal", "#26b5ce"),
    ]
    .iter()
    .enumerate()
    {
        set(
            rows,
            M::Project,
            k.projects[i],
            "name",
            Value::Str((*n).into()),
        );
        set(
            rows,
            M::Project,
            k.projects[i],
            "color",
            Value::Str((*c).into()),
        );
    }
    // Done glyph colour of these scenes.
    if let Some(r) = rows
        .iter_mut()
        .find(|r| r.model == M::WorkflowState && r.id == k.states[4])
    {
        r.fields
            .insert("color".into(), Value::Str("#6065db".into()));
    }
    let day = FIXED_NOW_MS / DAY;
    // label idx: 0 Bug, 1 Feature, 2 Improvement; project idx: 0 Harbormap, 1 Cedar, 2 Tidal.
    let specs: [Spec; 19] = [
        (
            20,
            "Build the room gallery with saved floor plans",
            2,
            1,
            Some(0),
            &[2],
            Some(0),
            None,
            Some(36),
        ),
        (
            12,
            "Send each venue a weekly bookings digest",
            2,
            1,
            Some(1),
            &[1, 2],
            Some(1),
            None,
            Some(36),
        ),
        (
            15,
            "Design the venue overview cards",
            2,
            1,
            Some(2),
            &[0],
            Some(0),
            None,
            Some(36),
        ),
        (
            17,
            "Add a dark theme switch",
            2,
            4,
            Some(3),
            &[0],
            Some(0),
            None,
            Some(36),
        ),
        (
            10,
            "Let guests leave arrival notes",
            2,
            4,
            Some(4),
            &[0, 1, 2],
            Some(1),
            None,
            Some(36),
        ),
        (
            14,
            "Design first-visit and empty pages",
            1,
            4,
            Some(1),
            &[2],
            Some(1),
            None,
            Some(36),
        ),
        (
            5,
            "Speed up the first calendar load",
            1,
            3,
            Some(0),
            &[0],
            Some(2),
            None,
            Some(0),
        ),
        (
            6,
            "Measure how long availability lookups take",
            1,
            4,
            Some(5),
            &[1],
            Some(2),
            Some(5),
            Some(35),
        ),
        (
            3,
            "Collect feedback from venues",
            0,
            0,
            None,
            &[],
            None,
            None,
            Some(35),
        ),
        (
            8,
            "Implement calendar feed export",
            4,
            1,
            Some(1),
            &[2],
            Some(2),
            None,
            Some(36),
        ),
        (
            19,
            "Create sharing and permission settings",
            4,
            3,
            Some(2),
            &[1],
            Some(0),
            None,
            Some(36),
        ),
        (
            11,
            "Suggest quieter booking times (first pass)",
            4,
            3,
            Some(3),
            &[2],
            Some(1),
            None,
            Some(36),
        ),
        (
            16,
            "Index the queries behind the venue overview",
            4,
            3,
            Some(4),
            &[0, 1, 2],
            Some(2),
            Some(5),
            Some(36),
        ),
        (
            1,
            "Set up the staging venue",
            4,
            3,
            Some(5),
            &[],
            None,
            None,
            Some(30),
        ),
        (
            2,
            "Draft the welcome messages",
            4,
            4,
            Some(6),
            &[1],
            Some(0),
            None,
            Some(30),
        ),
        (
            4,
            "Post booking alerts to chat",
            4,
            3,
            Some(1),
            &[2],
            Some(1),
            None,
            Some(31),
        ),
        (
            7,
            "Add spreadsheet export for bookings",
            4,
            4,
            Some(2),
            &[2],
            Some(2),
            None,
            Some(31),
        ),
        (
            9,
            "Create the guest profile page",
            4,
            3,
            Some(3),
            &[1],
            Some(0),
            None,
            Some(32),
        ),
        (
            13,
            "Implement sign-in with passkeys",
            4,
            2,
            Some(4),
            &[0],
            Some(1),
            None,
            Some(32),
        ),
    ];
    let iid = studio_iid;
    // Order inside a group follows the table (sort_key).
    let keys = fracindex::spread(specs.len());
    let mut by_num = vec![];
    for (i, sp) in specs.iter().enumerate() {
        let (num, title, st, prio, asg, lids, proj, parent, due) = *sp;
        by_num.push(num);
        // The list date column shows created_at: Jul 22 / Jul 21 (due only on HBR-5).
        let created = match due {
            Some(0) => (day + 35) * DAY + 12 * 3_600_000,
            Some(d) => (day + d) * DAY + 12 * 3_600_000,
            None => FIXED_NOW_MS,
        };
        let due = (due == Some(0)).then_some(0);
        let issue = Issue {
            id: iid(num),
            team_id: k.eng,
            number: num,
            title: title.into(),
            description: LoroBytes(richtext::from_plain(if num == 5 {
                "Find why the calendar waits on availability and shorten the first load"
            } else {
                "A sample issue for screen captures."
            })),
            state_id: k.states[st],
            priority: prio,
            assignee_id: asg.map(|a| k.users[a]),
            delegate_agent_id: None,
            label_ids: lids.iter().map(|l| lab[*l]).collect(),
            estimate: None,
            due_date: due.map(|d| day + d),
            parent_id: parent.map(iid),
            project_id: proj.map(|p| k.projects[p]),
            cycle_id: None,
            sort_key: keys[i].clone(),
            creator_id: k.me,
            created_at: created,
            archived_at: None,
        };
        let mut r = Row::new(M::Issue, issue.id, issue.to_fields());
        r.groups = vec![k.eng];
        rows.push(r);
    }
    super::studio_detail::studio_detail(rows, k, &by_num);
}
