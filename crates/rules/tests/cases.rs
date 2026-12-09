//! The case tables in `cases/`: what every app that applies a rule must answer.
use rules::{PriorityRule, reminder_choices};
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
