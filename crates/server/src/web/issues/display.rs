//! How a list is laid out, in the JSON that saved views and team defaults store (the desktop's
//! `DisplayOpts`). Only what changes the list itself is read; which columns show is the screen's.
//! Owns: `Display`, `Grouping`, `OrderBy`, `Completed`.
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Grouping {
    Status,
    Assignee,
    Project,
    Priority,
    Cycle,
    Label,
    None,
    Parent,
    Team,
    Milestone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum OrderBy {
    Priority,
    Updated,
    Created,
    Due,
    Title,
    Manual,
    /// Longest in its current status first.
    TimeInStatus,
}

/// Which finished issues are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Completed {
    All,
    Week,
    Month,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Display {
    pub grouping: Grouping,
    pub ordering: OrderBy,
    pub descending: bool,
    /// Finished issues newest first, whatever the ordering.
    pub completed_recency: bool,
    pub completed: Completed,
    pub show_sub_issues: bool,
    pub show_empty_groups: bool,
    /// A second level of headings, and the rows of a board.
    pub sub_grouping: Grouping,
    /// Sub-issues listed under their parent.
    pub nested: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            grouping: Grouping::Status,
            ordering: OrderBy::Priority,
            descending: false,
            completed_recency: false,
            completed: Completed::All,
            show_sub_issues: true,
            show_empty_groups: false,
            sub_grouping: Grouping::None,
            nested: false,
        }
    }
}

impl Display {
    /// What was asked for; the defaults for what is absent, or for a value this server does not
    /// know.
    pub fn parse(json: Option<&str>) -> Display {
        json.and_then(|j| serde_json::from_str(j).ok())
            .unwrap_or_default()
    }

    /// The second level, which repeating the first would not add.
    pub fn parts(&self) -> Grouping {
        if self.sub_grouping == self.grouping {
            Grouping::None
        } else {
            self.sub_grouping
        }
    }
}
