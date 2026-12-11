//! Issue templates read from the pool, in the order menus and settings list them.
//! Owns: `templates`, `template_summary`.
//! Not allowed: gpui, mutations.
use crate::i18n;
use model::*;
use sync_client::Pool;
use uuid::Uuid;

/// Every readable template: those of `first` team, then workspace ones, then other teams', each
/// by name. With `only_first`, other teams' are left out (they do not fit a draft of that team).
pub fn templates(pool: &Pool, first: Option<Uuid>, only_first: bool) -> Vec<IssueTemplate> {
    let mut all: Vec<IssueTemplate> = pool
        .all(ModelKind::IssueTemplate)
        .filter_map(Row::to_entity)
        .filter(|t: &IssueTemplate| !only_first || t.team_id.is_none() || t.team_id == first)
        .collect();
    all.sort_by_key(|t| {
        let rank = match t.team_id {
            Some(team) if Some(team) == first => 0,
            None => 1,
            Some(_) => 2,
        };
        (rank, t.team_id, t.name.to_lowercase(), t.id)
    });
    all
}

/// One line under a template's name: its title and how many sub-issues it creates.
pub fn template_summary(t: &IssueTemplate) -> String {
    let subs = sub_issue_titles(&t.sub_issues).count();
    let title = t.title.trim();
    let first = t.description.lines().map(str::trim).find(|l| !l.is_empty());
    let mut parts: Vec<String> = vec![];
    if !title.is_empty() {
        parts.push(title.to_string());
    } else if let Some(first) = first {
        parts.push(first.to_string());
    }
    match subs {
        0 => {}
        1 => parts.push(i18n::t(i18n::MAC_DATA_SUB_ISSUE_ONE).into()),
        n => parts.push(i18n::fill(
            i18n::t(i18n::MAC_DATA_SUB_ISSUE_MANY),
            "count",
            n,
        )),
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_name_the_title_and_sub_issues() {
        let mut t = IssueTemplate {
            id: Uuid::nil(),
            team_id: None,
            name: "Bug".into(),
            title: String::new(),
            description: "\nSteps to reproduce\n1.".into(),
            priority: 0,
            state_id: None,
            assignee_id: None,
            label_ids: vec![],
            project_id: None,
            estimate: None,
            sub_issues: String::new(),
            created_at: 0,
        };
        assert_eq!(template_summary(&t), "Steps to reproduce");
        t.title = "Bug: ".into();
        t.sub_issues = "a\nb".into();
        assert_eq!(template_summary(&t), "Bug: · 2 sub-issues");
    }
}
