//! Importing issues from a table: which column feeds which property, and the plan of what would
//! be created (the dry run the dialog shows).
//!
//! Owns: `ImportField`, `auto_map`, `ImportContext`; re-exports `plan`.
//! Not allowed: I/O, gpui, mutations.
mod plan;
mod values;

use crate::i18n;
pub use plan::*;

use std::collections::HashMap;
use uuid::Uuid;

/// A property a column can feed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportField {
    Id,
    Title,
    Description,
    Status,
    Priority,
    Estimate,
    Assignee,
    Labels,
    Project,
    DueDate,
    Created,
    Parent,
}

impl ImportField {
    pub const ALL: [ImportField; 12] = [
        ImportField::Title,
        ImportField::Description,
        ImportField::Status,
        ImportField::Priority,
        ImportField::Estimate,
        ImportField::Assignee,
        ImportField::Labels,
        ImportField::Project,
        ImportField::DueDate,
        ImportField::Created,
        ImportField::Id,
        ImportField::Parent,
    ];

    /// Name in the mapping menu.
    pub fn label(self) -> &'static str {
        match self {
            ImportField::Id => i18n::t(i18n::MAC_IMPORT_ID_LINKS_PARENTS),
            ImportField::Title => i18n::t(i18n::MAC_IMPORT_TITLE),
            ImportField::Description => i18n::t(i18n::MAC_IMPORT_DESCRIPTION),
            ImportField::Status => i18n::t(i18n::MAC_IMPORT_STATUS),
            ImportField::Priority => i18n::t(i18n::MAC_IMPORT_PRIORITY),
            ImportField::Estimate => i18n::t(i18n::MAC_IMPORT_ESTIMATE),
            ImportField::Assignee => i18n::t(i18n::MAC_IMPORT_ASSIGNEE),
            ImportField::Labels => i18n::t(i18n::MAC_IMPORT_LABELS),
            ImportField::Project => i18n::t(i18n::MAC_IMPORT_PROJECT),
            ImportField::DueDate => i18n::t(i18n::MAC_IMPORT_DUE_DATE),
            ImportField::Created => i18n::t(i18n::MAC_IMPORT_CREATED),
            ImportField::Parent => i18n::t(i18n::MAC_IMPORT_PARENT_ISSUE),
        }
    }

    /// Column names recognised, Linear's first.
    fn aliases(self) -> &'static [&'static str] {
        match self {
            ImportField::Id => &["id", "identifier", "issue id", "key", "issue key"],
            ImportField::Title => &["title", "name", "summary", "issue title"],
            ImportField::Description => &["description", "body", "details"],
            ImportField::Status => &["status", "state"],
            ImportField::Priority => &["priority"],
            ImportField::Estimate => &["estimate", "points", "story points"],
            ImportField::Assignee => &["assignee", "assignee email", "assigned to", "owner"],
            ImportField::Labels => &["labels", "label", "tags"],
            ImportField::Project => &["project", "project name"],
            ImportField::DueDate => &["due date", "due", "duedate"],
            ImportField::Created => &["created", "created at", "created date"],
            ImportField::Parent => &["parent issue", "parent", "parent id"],
        }
    }
}

/// A first guess from the header names: each property gets at most one column.
pub fn auto_map(headers: &[String]) -> Vec<Option<ImportField>> {
    let names: Vec<String> = headers
        .iter()
        .map(|h| h.trim().to_lowercase().replace('_', " "))
        .collect();
    let mut map = vec![None; headers.len()];
    for field in ImportField::ALL {
        // An earlier alias beats a later one wherever its column stands.
        let found = field
            .aliases()
            .iter()
            .find_map(|alias| (0..names.len()).find(|i| map[*i].is_none() && names[*i] == *alias));
        if let Some(i) = found {
            map[i] = Some(field);
        }
    }
    map
}

/// What the target workspace and team offer to the rows, detached from the pool so a plan can
/// be made in the background.
#[derive(Clone, Debug, Default)]
pub struct ImportContext {
    /// The team's statuses in board order: id, name, kind.
    pub states: Vec<(Uuid, String, i64)>,
    pub default_state: Uuid,
    /// Id, name, email.
    pub users: Vec<(Uuid, String, String)>,
    /// Labels an issue of the team may carry, the team's own first.
    pub labels: Vec<(Uuid, String)>,
    pub projects: Vec<(Uuid, String)>,
    /// Identifier (`ENG-12`, upper case) of every issue a parent column may name.
    pub existing: HashMap<String, Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_column_names_map_themselves() {
        let headers: Vec<String> = crate::data::COLUMNS.iter().map(|c| c.to_string()).collect();
        let map = auto_map(&headers);
        let at = |name: &str| map[headers.iter().position(|h| h == name).unwrap()];
        assert_eq!(at("Title"), Some(ImportField::Title));
        assert_eq!(at("ID"), Some(ImportField::Id));
        assert_eq!(at("Parent issue"), Some(ImportField::Parent));
        assert_eq!(at("Due Date"), Some(ImportField::DueDate));
        for ignored in ["Team", "Creator", "Cycle Number", "Cycle Name", "Archived"] {
            assert_eq!(at(ignored), None, "{ignored}");
        }
    }

    #[test]
    fn each_property_takes_one_column() {
        let headers: Vec<String> = ["name", "Summary", "TITLE", "due_date", "Tags"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            auto_map(&headers),
            [
                None,
                None,
                Some(ImportField::Title),
                Some(ImportField::DueDate),
                Some(ImportField::Labels)
            ]
        );
    }
}
