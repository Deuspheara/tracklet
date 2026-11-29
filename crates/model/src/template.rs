//! Issue templates: the limits of their text fields and the list of sub-issues they create.
//!
//! Owns: `sub_issue_titles`, `MAX_TEMPLATE_TEXT`, `MAX_SUB_ISSUES`, the template validation rules.
//! Not allowed: IO.
use crate::validate::MAX_TITLE;
use crate::value::{Fields, Value};

/// Longest template description, in characters.
pub const MAX_TEMPLATE_TEXT: usize = 50_000;
/// Most sub-issues one template creates (they are written in one transaction with the issue).
pub const MAX_SUB_ISSUES: usize = 50;
/// Most labels on one template.
pub const MAX_TEMPLATE_LABELS: usize = 50;

/// The sub-issue titles of a template: one per non-blank line, trimmed.
pub fn sub_issue_titles(sub_issues: &str) -> impl Iterator<Item = &str> {
    sub_issues.lines().map(str::trim).filter(|l| !l.is_empty())
}

/// The rule the template `fields` break, if any. The title may be empty (the author fills it in).
pub(crate) fn broken_rule(fields: &Fields) -> Option<&'static str> {
    let text = |f: &str| fields.get(f).and_then(Value::as_str);
    if text("title").is_some_and(|t| t.chars().count() > MAX_TITLE) {
        return Some("title too long");
    }
    if text("description").is_some_and(|t| t.chars().count() > MAX_TEMPLATE_TEXT) {
        return Some("template description too long");
    }
    if let Some(subs) = text("sub_issues") {
        if sub_issue_titles(subs).count() > MAX_SUB_ISSUES {
            return Some("a template creates at most 50 sub-issues");
        }
        if sub_issue_titles(subs).any(|t| t.chars().count() > MAX_TITLE) {
            return Some("sub-issue title too long");
        }
        // Blank lines carry no sub-issue but still take room.
        if subs.chars().count() > MAX_SUB_ISSUES * (MAX_TITLE + 2) {
            return Some("sub-issue list too long");
        }
    }
    if fields
        .get("label_ids")
        .and_then(Value::as_ids)
        .is_some_and(|l| l.len() > MAX_TEMPLATE_LABELS)
    {
        return Some("too many labels");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::IssueTemplate;
    use crate::meta::{Entity, ModelKind};
    use crate::row::{Row, groups_for};
    use crate::validate::validate_fields;
    use uuid::Uuid;

    fn template(team: Option<Uuid>) -> IssueTemplate {
        IssueTemplate {
            id: Uuid::from_u128(1),
            team_id: team,
            name: "Bug report".into(),
            title: String::new(),
            description: "Steps:\n".into(),
            priority: 2,
            state_id: None,
            assignee_id: None,
            label_ids: vec![],
            project_id: None,
            estimate: Some(3),
            sub_issues: "Reproduce\n\n  Fix  \n".into(),
            created_at: 0,
        }
    }

    #[test]
    fn sub_issues_are_the_non_blank_lines() {
        let t = template(None);
        assert_eq!(
            sub_issue_titles(&t.sub_issues).collect::<Vec<_>>(),
            ["Reproduce", "Fix"]
        );
    }

    #[test]
    fn rows_validate_and_follow_their_team_or_the_workspace() {
        let (ws, team) = (Uuid::from_u128(9), Uuid::from_u128(8));
        for (t, group) in [(template(Some(team)), team), (template(None), ws)] {
            let row = Row::from_entity(&t);
            assert_eq!(row.to_entity::<IssueTemplate>(), Some(t.clone()));
            validate_fields(ModelKind::IssueTemplate, &t.to_fields(), true).unwrap();
            assert_eq!(
                groups_for(ModelKind::IssueTemplate, ws, t.id, &row.fields),
                vec![group]
            );
        }
        let bad = |change: fn(&mut IssueTemplate)| {
            let mut t = template(None);
            change(&mut t);
            validate_fields(ModelKind::IssueTemplate, &t.to_fields(), true).is_err()
        };
        assert!(bad(|t| t.name = " ".into()));
        assert!(bad(|t| t.priority = 9));
        assert!(bad(|t| t.title = "x".repeat(MAX_TITLE + 1)));
        assert!(bad(|t| t.description = "x".repeat(MAX_TEMPLATE_TEXT + 1)));
        assert!(bad(|t| t.sub_issues = "a\n".repeat(MAX_SUB_ISSUES + 1)));
        assert!(bad(|t| t.sub_issues = "\n".repeat(100_000)));
        assert!(bad(|t| t.label_ids = vec![Uuid::nil(); 51]));
    }
}
