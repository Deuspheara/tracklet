//! The values of an initiative form, as the create / edit dialog hands them to the mutations.
//! Owns: `InitiativeDraft` (plain data).
use uuid::Uuid;

/// Everything a person sets on an initiative.
#[derive(Clone, Debug, PartialEq)]
pub struct InitiativeDraft {
    pub name: String,
    pub summary: String,
    pub description: String,
    pub status: i64,
    pub owner: Option<Uuid>,
    /// Days since the Unix epoch.
    pub target: Option<i64>,
    pub color: String,
    /// The initiative a new one is filed under (editing leaves the parent as it is).
    pub parent: Option<Uuid>,
}
