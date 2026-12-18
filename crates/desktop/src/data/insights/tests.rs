//! Unit tests of the insights data: grouping, ordering, medians, history dates and the series.
use super::*;
use crate::data::{CycleInfo, Lookup, TeamInfo, UserInfo};
use model::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn lookup() -> Lookup {
    let mut l = Lookup::default();
    for (n, name) in [(1, "Ada"), (2, "Bob"), (3, "Cyd")] {
        let user = UserInfo {
            id: id(n),
            name: name.into(),
            email: String::new(),
            is_agent: false,
            color: gpui::Hsla::default(),
            character: "cat",
            face: "wink",
        };
        l.users.insert(id(n), user);
    }
    l.teams.push(TeamInfo {
        id: id(10),
        name: "Eng".into(),
        key: "ENG".into(),
        ..Default::default()
    });
    for (n, starts) in [(20, 40), (21, 10)] {
        l.cycles.push(CycleInfo {
            id: id(n),
            team: id(10),
            number: 1,
            name: format!("Cycle {n}"),
            starts,
            ends: starts + 5,
            archived_at: None,
        });
    }
    l
}

fn fact(kind: i64, assignee: Option<u128>) -> Fact {
    Fact {
        kind,
        assignee: assignee.map(id),
        ..Default::default()
    }
}

fn cfg(measure: Measure, slice: Dimension, segment: Option<Dimension>) -> Config {
    Config {
        measure,
        slice,
        segment,
    }
}

fn keys(r: &Report) -> Vec<Key> {
    r.buckets.iter().map(|b| b.key).collect()
}

#[test]
fn statuses_follow_the_workflow_and_priorities_run_from_urgent_to_none() {
    let mut facts = vec![fact(3, None), fact(0, None), fact(2, None), fact(2, None)];
    for (f, p) in facts.iter_mut().zip([0, 4, 1, 2]) {
        f.priority = p;
    }
    let l = lookup();
    let by_status = aggregate(&facts, &cfg(Measure::Count, Dimension::Status, None), &l);
    assert_eq!(keys(&by_status), [Key::Num(0), Key::Num(2), Key::Num(3)]);
    assert_eq!(by_status.buckets[1].value, Some(2.));
    assert_eq!((by_status.total, by_status.issues), (Some(4.), 4));
    let by_priority = aggregate(&facts, &cfg(Measure::Count, Dimension::Priority, None), &l);
    assert_eq!(
        keys(&by_priority),
        [Key::Num(1), Key::Num(2), Key::Num(4), Key::Num(0)]
    );
}

#[test]
fn people_are_listed_largest_first_with_unassigned_last() {
    let facts = [
        fact(1, None),
        fact(1, None),
        fact(1, None),
        fact(1, Some(3)),
        fact(1, Some(2)),
        fact(1, Some(1)),
        fact(1, Some(2)),
    ];
    let r = aggregate(
        &facts,
        &cfg(Measure::Count, Dimension::Assignee, None),
        &lookup(),
    );
    assert_eq!(
        keys(&r),
        [Key::Id(id(2)), Key::Id(id(1)), Key::Id(id(3)), Key::Unset],
        "size, then name; unset after everyone even when it is the largest"
    );
}

#[test]
fn cycles_are_listed_by_start_date() {
    let mut facts = [fact(1, None), fact(1, None), fact(1, None)];
    facts[0].cycle = Some(id(20));
    facts[1].cycle = Some(id(21));
    let r = aggregate(
        &facts,
        &cfg(Measure::Count, Dimension::Cycle, None),
        &lookup(),
    );
    assert_eq!(keys(&r), [Key::Id(id(21)), Key::Id(id(20)), Key::Unset]);
}

#[test]
fn an_issue_counts_once_per_label_and_once_in_the_total() {
    let mut facts = [fact(1, None), fact(1, None)];
    facts[0].labels = vec![id(30), id(31)];
    let r = aggregate(
        &facts,
        &cfg(Measure::Count, Dimension::Label, None),
        &lookup(),
    );
    assert_eq!(r.buckets.len(), 3);
    assert_eq!(r.total, Some(2.));
    assert_eq!(r.buckets.iter().map(|b| b.issues).sum::<usize>(), 3);
}

#[test]
fn estimates_add_up_and_say_how_many_issues_have_one() {
    let mut facts = [fact(1, Some(1)), fact(2, Some(1)), fact(2, Some(2))];
    facts[0].estimate = Some(3);
    facts[2].estimate = Some(5);
    let r = aggregate(
        &facts,
        &cfg(
            Measure::Estimate,
            Dimension::Assignee,
            Some(Dimension::Status),
        ),
        &lookup(),
    );
    assert_eq!((r.total, r.samples, r.issues), (Some(8.), 2, 3));
    assert_eq!(r.segments, [Key::Num(1), Key::Num(2)]);
    let ada = r.buckets.iter().find(|b| b.key == Key::Id(id(1))).unwrap();
    assert_eq!((ada.value, ada.samples, ada.issues), (Some(3.), 1, 2));
    let parts: Vec<_> = ada
        .parts
        .iter()
        .map(|p| (p.key, p.value, p.issues))
        .collect();
    assert_eq!(parts, [(Key::Num(1), 3., 1), (Key::Num(2), 0., 1)]);
}

#[test]
fn durations_are_medians_over_dated_issues_and_never_segmented() {
    let mut facts = [fact(3, None), fact(3, None), fact(3, None), fact(3, None)];
    for (f, days) in facts.iter_mut().zip([2, 4, 20]) {
        f.done = Some(days * DAY);
        f.started = Some((days - 1) * DAY);
    }
    let l = lookup();
    let c = cfg(
        Measure::LeadTime,
        Dimension::Status,
        Some(Dimension::Assignee),
    );
    let r = aggregate(&facts, &c, &l);
    assert_eq!((r.total, r.samples, r.issues), (Some(4.), 3, 4));
    assert!(r.segments.is_empty() && r.buckets[0].parts.is_empty());
    let r = aggregate(
        &facts,
        &cfg(Measure::CycleTime, Dimension::Status, None),
        &l,
    );
    assert_eq!(r.total, Some(1.));
    let undated = aggregate(
        &[fact(1, None)],
        &cfg(Measure::LeadTime, Dimension::Status, None),
        &l,
    );
    assert_eq!((undated.total, undated.buckets[0].value), (None, None));
    assert_eq!(median(&mut [1., 2., 3., 10.]), Some(2.5));
}

fn change(at: i64, from: i64, to: i64) -> Change {
    Change {
        at,
        from: Some(from),
        to: Some(to),
    }
}

#[test]
fn dates_come_from_the_status_history() {
    // Started, finished, reopened, finished again.
    let mut h = [
        change(50, 3, 2),
        change(10, 1, 2),
        change(20, 2, 3),
        change(90, 2, 3),
    ];
    assert_eq!(moments(0, &mut h), (Some(10), Some(90)));
    // Created in progress: work started at creation.
    assert_eq!(moments(5, &mut [change(30, 2, 3)]), (Some(5), Some(30)));
    // Closed straight from Todo: completed, but no cycle time.
    assert_eq!(moments(0, &mut [change(30, 1, 3)]), (None, Some(30)));
    // Moving between two done states keeps the first completion.
    let mut h = [change(30, 1, 3), change(60, 3, 3)];
    assert_eq!(moments(0, &mut h).1, Some(30));
    // No history: nothing is made up.
    assert_eq!(moments(0, &mut []), (None, None));
}

#[test]
fn the_series_picks_its_unit_and_has_no_holes() {
    let today = 20_000;
    let at = |day: i64| Fact {
        created: day * DAY + 1,
        ..Default::default()
    };
    let mut done = at(today - 3);
    done.kind = STATE_DONE;
    done.done = Some((today - 1) * DAY);
    let t = trend(&[at(today - 3), done.clone()], today);
    assert_eq!((t.unit, t.periods.len()), (Unit::Day, 7), "at least a week");
    assert_eq!((t.created, t.completed, t.earlier), (2, 1, 0));
    assert_eq!(t.periods.last().unwrap().start, today);
    assert_eq!(t.periods[5].completed, 1);
    let weeks = trend(&[at(today - 60), done.clone()], today);
    assert_eq!(weeks.unit, Unit::Week);
    assert!(
        weeks
            .periods
            .windows(2)
            .all(|w| w[1].start - w[0].start == 7)
    );
    let months = trend(&[at(today - 2_000), done], today);
    assert_eq!(months.unit, Unit::Month);
    assert_eq!(months.periods.len(), MAX_PERIODS);
    assert_eq!(months.earlier, 1);
    assert!(trend(&[], today).periods.is_empty());
}

/// Rows written before creation times were bounded are still in databases.
#[test]
fn a_stored_time_far_outside_the_calendar_still_charts() {
    let (send, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for ms in [i64::MIN, -4_000_000_000_000_000, i64::MAX] {
            let f = Fact {
                kind: STATE_DONE,
                created: ms,
                done: Some(ms),
                ..Default::default()
            };
            send.send(trend(&[f], 20_000)).ok();
        }
    });
    let limit = std::time::Duration::from_secs(2);
    let next = || answered.recv_timeout(limit).expect("no chart in time");
    // Before 1970 counts as 1970, older than the months shown.
    for _ in 0..2 {
        let t = next();
        assert_eq!((t.unit, t.periods.len()), (Unit::Month, MAX_PERIODS));
        assert_eq!(t.earlier, 2);
    }
    // Far ahead counts as tomorrow, the latest the server accepts.
    let t = next();
    assert_eq!(t.periods.last().unwrap().start, 20_001);
    assert_eq!((t.created, t.completed), (1, 1));
}

#[test]
fn done_issues_without_a_date_are_reported() {
    let f = fact(STATE_DONE, None);
    assert_eq!(trend(&[f], 100).undated, 1);
}

#[test]
fn values_read_naturally() {
    assert_eq!(Measure::Count.format(12.), "12");
    assert_eq!(Measure::LeadTime.format(0.2), "5 h");
    assert_eq!(Measure::LeadTime.format(4.0), "4 d");
    assert_eq!(Measure::LeadTime.format(4.25), "4.2 d");
    assert_eq!(Measure::LeadTime.format(31.4), "31 d");
}

#[test]
fn ten_thousand_issues_aggregate_quickly() {
    let mut l = lookup();
    l.users.clear();
    let facts: Vec<Fact> = (0..10_000u128)
        .map(|i| Fact {
            kind: (i % 5) as i64,
            priority: (i % 5) as i64,
            assignee: Some(id(1000 + i % 40)),
            labels: vec![id(2000 + i % 25), id(3000 + i % 7)],
            estimate: Some((i % 8) as i64),
            created: (i as i64 % 400) * DAY,
            done: Some(((i as i64 % 400) + 3) * DAY),
            ..Default::default()
        })
        .collect();
    let started = web_time::Instant::now();
    let r = aggregate(
        &facts,
        &cfg(Measure::Count, Dimension::Label, Some(Dimension::Assignee)),
        &l,
    );
    let t = trend(&facts, 500);
    let took = started.elapsed();
    assert_eq!(r.issues, 10_000);
    assert_eq!(t.created + t.completed + t.earlier, 20_000);
    eprintln!("aggregate + trend over 10k issues: {took:?}");
    assert!(took.as_millis() < 1_500, "{took:?}");
}
