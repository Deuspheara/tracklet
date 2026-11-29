use super::super::Filter;
use super::*;
use serde_json::json;

const ME: Uuid = Uuid::from_u128(1);
const OTHER: Uuid = Uuid::from_u128(2);
const TODO: Uuid = Uuid::from_u128(10);
const DONE: Uuid = Uuid::from_u128(11);
const LABEL_A: Uuid = Uuid::from_u128(20);
const LABEL_B: Uuid = Uuid::from_u128(21);
const TODAY: i64 = 20_000;

fn issue(fields: &[(&str, Value)]) -> Row {
    let fields = fields
        .iter()
        .map(|(name, value)| (name.to_string(), value.clone()))
        .collect();
    Row::new(ModelKind::Issue, Uuid::from_u128(100), fields)
}

fn holds(filter: serde_json::Value, row: &Row) -> bool {
    let state_kinds = HashMap::from([(TODO, STATE_TODO), (DONE, STATE_DONE)]);
    let state_since = HashMap::new();
    let facts = Facts::default();
    let context = Context {
        me: ME,
        now_ms: TODAY * DAY_MS,
        today: TODAY,
        state_kinds: &state_kinds,
        state_since: &state_since,
        facts: &facts,
    };
    Filter::parse(&filter.to_string())
        .expect("a filter")
        .matches(row, &context)
}

fn clause(field: &str, op: &str, values: serde_json::Value) -> serde_json::Value {
    json!({ "clauses": [{ "f": field, "o": op, "v": values }] })
}

#[test]
fn people_may_be_me_someone_or_nobody() {
    let mine = issue(&[("assignee_id", Value::Id(ME))]);
    let nobodys = issue(&[]);
    assert!(holds(clause("assignee", "is", json!(["me"])), &mine));
    assert!(holds(clause("assignee", "is", json!(["none"])), &nobodys));
    assert!(holds(clause("assignee", "is", json!([OTHER, "me"])), &mine));
    assert!(!holds(clause("assignee", "is_not", json!(["me"])), &mine));
}

#[test]
fn labels_include_any_all_or_none() {
    let both = issue(&[("label_ids", Value::Ids(vec![LABEL_A]))]);
    let pair = json!([LABEL_A, LABEL_B]);
    assert!(holds(clause("label", "any", pair.clone()), &both));
    assert!(!holds(clause("label", "all", pair.clone()), &both));
    assert!(!holds(clause("label", "none", pair), &both));
}

#[test]
fn overdue_is_about_unfinished_work() {
    let late = |state| {
        issue(&[
            ("state_id", Value::Id(state)),
            ("due_date", Value::Int(TODAY - 1)),
        ])
    };
    let overdue = clause("due", "is", json!([{ "t": "overdue" }]));
    assert!(holds(overdue.clone(), &late(TODO)));
    assert!(!holds(overdue, &late(DONE)));
}

#[test]
fn groups_and_the_any_switch_combine_clauses() {
    let row = issue(&[("priority", Value::Int(1))]);
    let urgent = json!({ "f": "priority", "o": "is", "v": [1] });
    let low = json!({ "f": "priority", "o": "is", "v": [4] });
    assert!(!holds(json!({ "clauses": [urgent, low] }), &row));
    assert!(holds(
        json!({ "clauses": [urgent, low], "any": true }),
        &row
    ));
    // An empty group is no condition, even under "any".
    let with_empty = json!({ "any": true, "clauses": [low], "groups": [{ "clauses": [] }] });
    assert!(!holds(with_empty, &row));
    let nested =
        json!({ "clauses": [urgent], "groups": [{ "any": true, "clauses": [low, urgent] }] });
    assert!(holds(nested, &row));
}

#[test]
fn old_views_and_unknown_clauses_are_read() {
    let row = issue(&[("priority", Value::Int(2)), ("state_id", Value::Id(TODO))]);
    assert!(holds(json!({ "kinds": [1], "priority": 2 }), &row));
    assert!(!holds(json!({ "kinds": [3] }), &row));
    assert!(holds(clause("from_the_future", "is", json!([1])), &row));
    assert!(Filter::parse("[1]").is_none());
}

#[test]
fn dates_are_counted_or_typed() {
    assert_eq!(date_start("1w", 100), Some(93));
    assert_eq!(date_start("1970-01-02", 0), Some(1));
    assert_eq!(date_start("2024-03-01", 0), Some(19_783));
    assert_eq!(date_start("2023-02-29", 0), None);
    assert_eq!(date_start("soon", 0), None);
}
