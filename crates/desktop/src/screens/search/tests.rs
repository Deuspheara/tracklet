//! Unit tests for the search query parser.
//! Covers: operators split from free text, ID queries.
use super::*;

#[test]
fn operators_are_split_from_text() {
    let p = parse_query("login assignee:me status:todo crash");
    assert_eq!(p.text, "login crash");
    assert_eq!(p.assignee.as_deref(), Some("me"));
    assert_eq!(p.status.as_deref(), Some("todo"));
    assert_eq!(parse_query("foo:bar").text, "foo:bar");
}

#[test]
fn id_queries() {
    assert_eq!(id_query("HBR-12"), Some((Some("HBR".into()), 12)));
    assert_eq!(id_query("hbr12"), Some((Some("HBR".into()), 12)));
    assert_eq!(id_query("12"), Some((None, 12)));
    assert_eq!(id_query("fix login"), None);
    assert_eq!(id_query("v2-3"), None);
}
