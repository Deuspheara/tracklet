//! Scenes `my-issues-*`, `search-*` (data part).
//!
//! Owns: `my_issues_ref`.
use super::builders::*;
use model::*;

/// My issues ref (`my-issues-created-light.png`): 15 issues created by me, newest first, statuses and
/// priorities as in the screenshot; other numbers are created by someone else so they stay out of the tab.
pub(super) fn my_issues_ref(rows: &mut [Row], k: &Ids) {
    use ModelKind as M;
    let day = FIXED_NOW_MS / DAY;
    let iid = |n: i64| {
        if n == 5 {
            id(1000)
        } else {
            id(1100 + n as u128)
        }
    };
    // (number, title, state idx, priority, created day offset, parent)
    // state idx: 1 Todo, 2 In Progress, 4 Done (workflow order of the fixture).
    type R = (i64, &'static str, usize, i64, i64, Option<i64>);
    let table: [R; 15] = [
        (
            20,
            "Build the room gallery with saved floor maps",
            2,
            1,
            36,
            None,
        ),
        (19, "Create sharing and permission settings", 4, 3, 36, None),
        (
            18,
            "Embed outside calendars (maps, forms and more)",
            4,
            4,
            36,
            None,
        ),
        (17, "Add a dark theme switch", 2, 4, 36, None),
        (16, "Implement shared calendar editing", 4, 3, 36, None),
        (15, "Design the venue overview cards", 2, 1, 36, None),
        (14, "Design first-visit and empty pages", 1, 4, 36, None),
        (
            13,
            "Ship the beta phone apps (iOS and Android)",
            4,
            2,
            36,
            None,
        ),
        (
            12,
            "Send each venue a weekly bookings digest",
            2,
            1,
            36,
            None,
        ),
        (
            11,
            "Suggest quieter booking times (first pass)",
            4,
            3,
            36,
            None,
        ),
        (10, "Let guests leave arrival notes", 2, 4, 36, None),
        (9, "Implement the opening hours timeline", 4, 4, 36, None),
        (8, "Implement calendar feed export", 4, 1, 36, None),
        (5, "Speed up the first calendar load", 1, 4, 35, None),
        (
            6,
            "Measure how long availability lookups take",
            1,
            4,
            35,
            Some(5),
        ),
    ];
    for (i, (n, title, st, prio, d, parent)) in table.into_iter().enumerate() {
        let rid = iid(n);
        set(rows, M::Issue, rid, "title", Value::Str(title.into()));
        set(rows, M::Issue, rid, "state_id", Value::Id(k.states[st]));
        set(rows, M::Issue, rid, "priority", Value::Int(prio));
        // HBR-5 sorts above HBR-6 (created later); the rest by number.
        let created = (day + d) * DAY + 12 * 3_600_000 + if n == 5 { 60_000 } else { 0 } - i as i64;
        set(rows, M::Issue, rid, "created_at", Value::Int(created));
        set(
            rows,
            M::Issue,
            rid,
            "parent_id",
            parent.map_or(Value::Null, |p| Value::Id(iid(p))),
        );
        set(rows, M::Issue, rid, "creator_id", Value::Id(k.me));
    }
    // Not created by me: hidden from the Created tab. HBR-7 is the done sub-issue that makes HBR-5 "1/2".
    for n in [1, 2, 3, 4, 7] {
        set(rows, M::Issue, iid(n), "creator_id", Value::Id(k.users[1]));
    }
    set(rows, M::Issue, iid(7), "parent_id", Value::Id(iid(5)));
    set(rows, M::Issue, iid(7), "state_id", Value::Id(k.states[4]));
}
