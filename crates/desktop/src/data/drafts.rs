//! A saved draft of a new issue, as the composer writes and reads it.
//! Owns: `DraftData`.
//! Not allowed: rendering or mutation.
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What the composer held. Ids may have gone since: they are checked when it is opened.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DraftData {
    pub title: String,
    pub description: String,
    pub sub_issues: String,
    pub team: Uuid,
    pub state: Option<Uuid>,
    pub priority: i64,
    pub assignee: Option<Uuid>,
    pub parent: Option<Uuid>,
    pub project: Option<Uuid>,
    pub labels: Vec<Uuid>,
    pub due: Option<i64>,
    pub estimate: Option<i64>,
    pub repeat: Option<(i64, i64)>,
}

impl DraftData {
    /// Whether there is anything worth keeping.
    pub fn has_text(&self) -> bool {
        [&self.title, &self.description, &self.sub_issues]
            .iter()
            .any(|t| !t.trim().is_empty())
    }
}
