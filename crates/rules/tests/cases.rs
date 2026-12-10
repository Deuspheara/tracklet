//! The case tables in `cases/`: what every app that applies a rule must answer.
use rules::date::parse_date;
use rules::{
    PriorityRule, TRIAGE_SNOOZE_DAYS, inbox_snooze_choices, next_occurrence, reminder_choices,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Item {
    kind: i64,
    from_agent: bool,
    urgent_issue: bool,
}

#[derive(Deserialize)]
struct Priority {
    name: String,
    rule: PriorityRule,
    item: Item,
    holds: bool,
}

#[test]
fn inbox_priority() {
    let cases: Vec<Priority> =
        serde_json::from_str(include_str!("../cases/inbox_priority.json")).expect("the table");
    assert!(!cases.is_empty());
    for case in cases {
        let Item {
            kind,
            from_agent,
            urgent_issue,
        } = case.item;
        assert_eq!(
            case.rule.holds(kind, from_agent, urgent_issue),
            case.holds,
            "{}",
            case.name
        );
    }
}

#[derive(Deserialize)]
struct Reminders {
    now: i64,
    choices: Vec<(String, i64)>,
}

#[test]
fn reminders() {
    let table: Reminders =
        serde_json::from_str(include_str!("../cases/reminder_choices.json")).expect("the table");
    let offered: Vec<(String, i64)> = reminder_choices(table.now)
        .map(|(label, at)| (label.to_string(), at))
        .into();
    assert_eq!(offered, table.choices);
}

#[derive(Deserialize)]
struct Dates {
    today: i64,
    cases: Vec<(String, Option<i64>)>,
}

#[test]
fn typed_dates() {
    let table: Dates =
        serde_json::from_str(include_str!("../cases/parse_date.json")).expect("the table");
    assert!(!table.cases.is_empty());
    for (text, day) in table.cases {
        assert_eq!(parse_date(&text, table.today), day, "{text:?}");
    }
}

#[derive(Deserialize)]
struct Series {
    anchor: i64,
    unit: i64,
    every: i64,
    after: i64,
    next: i64,
}

#[test]
fn recurrence() {
    let cases: Vec<Series> =
        serde_json::from_str(include_str!("../cases/next_occurrence.json")).expect("the table");
    assert!(!cases.is_empty());
    for c in cases {
        assert_eq!(
            next_occurrence(c.anchor, c.unit, c.every, c.after),
            c.next,
            "from {} after {}",
            c.anchor,
            c.after
        );
    }
}

#[derive(Deserialize)]
struct Weekend {
    when: String,
    now: i64,
    utc_offset_ms: i64,
    until: i64,
}

#[derive(Deserialize)]
struct Snoozes {
    now: i64,
    inbox: Vec<(String, i64)>,
    weekend: Vec<Weekend>,
    triage_days: Vec<(i64, String)>,
}

#[test]
fn snoozes() {
    let table: Snoozes =
        serde_json::from_str(include_str!("../cases/snooze_choices.json")).expect("the table");
    let inbox: Vec<(String, i64)> = inbox_snooze_choices(table.now, |_| 0)
        .map(|(label, at)| (label.to_string(), at))
        .into();
    assert_eq!(inbox, table.inbox);
    for c in table.weekend {
        let [_, _, (_, until), _] = inbox_snooze_choices(c.now, |_| c.utc_offset_ms);
        assert_eq!(until, c.until, "{}", c.when);
    }
    let triage: Vec<(i64, String)> = TRIAGE_SNOOZE_DAYS
        .map(|(days, label)| (days, label.to_string()))
        .into();
    assert_eq!(triage, table.triage_days);
}
