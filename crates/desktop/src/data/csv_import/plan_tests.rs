//! Dry-run tests: matching, skipping, opt-in labels, parents and hostile values.
use super::*;
use crate::data::{auto_map, parse};

fn u(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn context() -> ImportContext {
    ImportContext {
        states: vec![
            (u(1), "Backlog".into(), STATE_BACKLOG),
            (u(2), "Todo".into(), STATE_TODO),
            (u(3), "Doing".into(), STATE_STARTED),
            (u(4), "Shipped".into(), STATE_DONE),
        ],
        default_state: u(2),
        users: vec![
            (u(10), "Ada".into(), "ada@x.com".into()),
            (u(11), "Sam".into(), "sam@x.com".into()),
            (u(12), "Sam".into(), "sam2@x.com".into()),
        ],
        labels: vec![(u(20), "Bug".into())],
        projects: vec![(u(30), "Apollo".into())],
        existing: [("ENG-7".to_string(), u(40))].into_iter().collect(),
    }
}

fn run(csv: &str, create_labels: bool) -> Plan {
    let table = parse(csv).unwrap();
    plan(&table, &auto_map(&table.headers), &context(), create_labels)
}

fn note<'a>(p: &'a Plan, part: &str) -> &'a Note {
    p.notes
        .iter()
        .find(|n| n.what.contains(part))
        .unwrap_or_else(|| panic!("no note about {part}: {:?}", p.notes))
}

#[test]
fn values_are_matched_by_name_and_the_rest_is_reported() {
    let p = run(
        "Title,Status,Priority,Estimate,Assignee,Labels,Project,Due Date,Description\n\
         One,doing,High,3,ADA@x.com,\"bug, New one\",apollo,2025-06-14,\"line\r\nnext\"\n\
         Two,Done,whatever,soon,Sam,New one,Zeus,never,\n\
         ,Todo,,,,,,,\n\
         Three,Wat,,,nobody,,,,\n",
        false,
    );
    assert_eq!(p.skipped, vec![(4, "no title")]);
    assert_eq!(p.issues.len(), 3);
    let one = &p.issues[0];
    assert_eq!((one.state, one.priority, one.estimate), (u(3), 2, Some(3)));
    assert_eq!(
        (one.assignee, one.project, one.due),
        (Some(u(10)), Some(u(30)), Some(20_253))
    );
    assert_eq!(one.labels, vec![LabelRef::Existing(u(20))]);
    assert_eq!(richtext::to_plain(&one.description), "line\nnext");
    // "Done" names no status here: the first of that kind.
    let two = &p.issues[1];
    assert_eq!((two.state, two.assignee), (u(4), None), "two Sams");
    assert_eq!(p.issues[2].state, u(2));
    assert!(p.new_labels.is_empty());
    assert_eq!(note(&p, "Labels that do not exist").count, 2);
    assert_eq!(note(&p, "Unknown assignees").examples, ["Sam", "nobody"]);
    for part in [
        "Unknown statuses",
        "Unknown priorities",
        "Unreadable estimates",
        "Projects that do not exist",
        "Unreadable due dates",
    ] {
        assert_eq!(note(&p, part).count, 1, "{part}");
    }
}

#[test]
fn missing_labels_are_created_once_only_when_asked() {
    let csv = "Title,Labels\nA,\"New, bug\"\nB,\" new ,Other\"\n,Unused\n";
    let p = run(csv, true);
    assert_eq!(p.new_labels, ["New", "Other"]);
    assert_eq!(p.issues[1].labels, vec![LabelRef::New(0), LabelRef::New(1)]);
    assert!(run(csv, false).new_labels.is_empty());
}

#[test]
fn parents_come_first_and_loops_are_cut() {
    let p = run(
        "ID,Title,Parent issue\n\
         A-3,grandchild,A-2\n\
         A-2,child,a-1\n\
         A-1,root,\n\
         A-4,under existing,ENG-7\n\
         A-5,lost,ZZ-1\n\
         B-1,loop one,B-2\n\
         B-2,loop two,B-1\n\
         C-1,own parent,C-1\n",
        false,
    );
    let titles: Vec<&str> = p.issues.iter().map(|i| i.title.as_str()).collect();
    let at = |t: &str| titles.iter().position(|x| *x == t).unwrap();
    assert!(at("root") < at("child") && at("child") < at("grandchild"));
    assert_eq!(
        p.issues[at("grandchild")].parent,
        Some(ParentRef::Planned(at("child")))
    );
    assert_eq!(
        p.issues[at("under existing")].parent,
        Some(ParentRef::Existing(u(40)))
    );
    for (i, issue) in p.issues.iter().enumerate() {
        if let Some(ParentRef::Planned(parent)) = issue.parent {
            assert!(parent < i, "{} before its parent", issue.title);
        }
    }
    assert_eq!(note(&p, "cannot be found").count, 2);
    assert_eq!(note(&p, "loop").count, 1);
}

#[test]
fn defused_formulas_and_oversized_values_are_restored_and_bounded() {
    let long = "x".repeat(MAX_TITLE + 5);
    let p = run(
        &format!("Title,Description\n\"'=1+1\",\"'- item\"\n{long},\n\"a\tb\u{1}\",\n"),
        false,
    );
    assert_eq!(p.issues[0].title, "=1+1");
    // A description is markdown: the restored "- item" is a list item.
    let description = richtext::layout_of(&p.issues[0].description);
    assert_eq!(description.text, "item");
    assert_eq!(description.blocks, [richtext::Block::Bullet]);
    assert_eq!(p.issues[1].title.chars().count(), MAX_TITLE);
    assert_eq!(p.issues[2].title, "a b");
}
