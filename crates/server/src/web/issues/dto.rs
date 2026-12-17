//! The shapes of issues on the web API.
use crate::ai::signature::Signature;
use crate::web::rich::Line;
use model::{STATE_CANCELED, STATE_DONE};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// What a list row shows.
#[derive(Serialize, ToSchema)]
pub struct IssueSummary {
    pub id: Uuid,
    /// Such as `ENG-12`.
    pub identifier: String,
    pub number: i64,
    pub team_id: Uuid,
    pub title: String,
    pub state_id: Uuid,
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    pub priority: i64,
    pub assignee_id: Option<Uuid>,
    pub delegate_agent_id: Option<Uuid>,
    pub creator_id: Uuid,
    pub label_ids: Vec<Uuid>,
    pub project_id: Option<Uuid>,
    pub cycle_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    /// The milestone of its project it counts towards.
    pub milestone_id: Option<Uuid>,
    pub estimate: Option<i64>,
    /// Days since 1970-01-01.
    pub due_on: Option<i64>,
    /// Milliseconds since 1970.
    pub created_at: i64,
    pub updated_at: i64,
    /// Since when it has had its status.
    pub state_since: i64,
    pub sub_issues: Progress,
}

/// How much of a set of issues is finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Progress {
    pub total: u32,
    pub done: u32,
}

impl Progress {
    /// Count one issue whose status is of `kind`. Canceled work is neither done nor still to do.
    pub fn count(&mut self, kind: i64) {
        self.add(kind, 1);
    }

    /// Count `amount` of work on an issue whose status is of `kind`.
    pub fn add(&mut self, kind: i64, amount: u32) {
        if kind != STATE_CANCELED {
            self.total = self.total.saturating_add(amount);
            if kind == STATE_DONE {
                self.done = self.done.saturating_add(amount);
            }
        }
    }
}

/// Enough of an issue to link to it.
#[derive(Serialize, ToSchema)]
pub struct IssueLink {
    pub id: Uuid,
    pub identifier: String,
    pub title: String,
    pub state_id: Uuid,
}

/// A heading of a grouped list.
#[derive(Serialize, ToSchema)]
pub struct IssueGroup {
    /// Names the heading: `status:2:In Progress`, `priority:1`, `assignee:<id>`,
    /// `project:none` and the like.
    pub key: String,
    pub name: String,
    /// The priority or the id its issues have; absent for "none" and for statuses.
    pub value: Option<String>,
    /// For a status heading: 0 backlog, 1 todo, 2 started, 3 done, 4 canceled.
    pub kind: Option<i64>,
    pub color: Option<String>,
    /// For a status heading: the statuses whose issues belong here (several teams may share a
    /// name).
    pub state_ids: Vec<Uuid>,
    /// All issues under it that match, on this page or not.
    pub count: usize,
    /// The second level of headings, when the list has one.
    #[schema(no_recursion)]
    pub parts: Vec<IssueGroup>,
}

#[derive(Serialize, ToSchema)]
pub struct IssuePage {
    /// In list order: by group, then by the requested order.
    pub items: Vec<IssueSummary>,
    /// In list order; only groups that have issues.
    pub groups: Vec<IssueGroup>,
    pub total: usize,
    /// Pass as `cursor` for the next page; absent on the last one.
    pub next_cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Description {
    pub lines: Vec<Line>,
    /// Send back when saving, so that a text changed meanwhile is not overwritten.
    pub version: String,
}

#[derive(Serialize, ToSchema)]
pub struct ReactionCount {
    pub emoji: String,
    pub count: u32,
    /// The caller is one of them.
    pub mine: bool,
}

#[derive(Serialize, ToSchema)]
pub struct IssueComment {
    pub id: Uuid,
    pub author_id: Uuid,
    pub lines: Vec<Line>,
    pub parent_id: Option<Uuid>,
    pub created_at: i64,
    pub reactions: Vec<ReactionCount>,
}

/// One recorded change of an issue.
#[derive(Serialize, ToSchema)]
pub struct Activity {
    pub id: Uuid,
    pub actor_id: Uuid,
    pub actor_name: String,
    /// The changed field, such as `state_id`.
    pub field: String,
    /// Old and new value as people read them; absent when there was none.
    pub from: Option<String>,
    pub to: Option<String>,
    pub created_at: i64,
    /// Who prepared it, when an agent, an API key or a connected app did. Told on the issue's
    /// page; the journal says it on its own lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<Signature>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Blocks,
    BlockedBy,
    Related,
    DuplicateOf,
    DuplicatedBy,
}

#[derive(Serialize, ToSchema)]
pub struct Relation {
    pub id: Uuid,
    pub kind: RelationKind,
    pub issue: IssueLink,
}

#[derive(Serialize, ToSchema)]
pub struct IssueAttachment {
    pub id: Uuid,
    pub filename: String,
    pub size: i64,
    pub content_type: String,
    pub created_at: i64,
}

/// A pull request, branch or commit that names the issue.
#[derive(Serialize, ToSchema)]
pub struct CodeLink {
    pub id: Uuid,
    /// Where it is: `github`, `gitlab`.
    pub provider: String,
    /// 0 pull request, 1 branch, 2 commit.
    pub kind: i64,
    /// 0 open, 1 draft, 2 merged, 3 closed.
    pub state: i64,
    /// `owner/name`.
    pub repo: String,
    /// The pull request's number; 0 for a branch or a commit.
    pub number: i64,
    pub title: String,
    pub reference: String,
    pub url: String,
}

/// Where someone (an agent, mostly) works on the issue: a branch, with how far it has got.
#[derive(Serialize, ToSchema)]
pub struct IssueBranch {
    pub id: Uuid,
    pub branch: String,
    /// `owner/name` or `group/project`; empty when not given.
    pub repo: String,
    /// What its person said: 0 uncommitted, 1 committed, 2 pushed.
    pub status: i64,
    /// `uncommitted`, `committed`, `pushed`, `pr_open`, `mr_open`, `pr_draft`, `mr_draft`,
    /// `merged` or `closed`: a linked pull or merge request of the branch decides it, else
    /// `status` (`model::workspace_chip`).
    pub chip: String,
    /// The chip as the screens write it: "PR open", "Merged".
    pub chip_label: String,
    /// The pull or merge request (or the branch at the forge) that decided the chip.
    pub link_url: Option<String>,
    pub user_id: Uuid,
    pub updated_at: i64,
}

/// Where someone (an agent, mostly) stands on the issue, with the proof they give (TRK-445).
/// What they declare: nothing here is checked. An empty text is none.
#[derive(Serialize, ToSchema)]
pub struct IssueCheckpointNote {
    pub id: Uuid,
    pub step: String,
    pub next: String,
    pub tests: String,
    pub not_verified: String,
    /// An `https` address.
    pub pr_url: String,
    /// An `https` address.
    pub capture_url: String,
    pub user_id: Uuid,
    pub updated_at: i64,
}

/// Whether the reader follows an issue (TRK-194).
#[derive(Serialize, ToSchema)]
pub struct IssueFollowing {
    pub subscribed: bool,
    /// Their own choice decided it (`issue_subscription`), not the implicit rule: they made the
    /// issue, have it, commented on it or were notified about it.
    pub explicit: bool,
}

/// One version of an issue's description.
#[derive(Serialize, ToSchema)]
pub struct DescriptionVersion {
    pub id: Uuid,
    /// 1 for the oldest kept.
    pub number: usize,
    pub author_id: Uuid,
    pub author_name: String,
    /// When the stretch of edits began and last went on.
    pub created_at: i64,
    pub updated_at: i64,
    /// Lines added and removed since the version before.
    pub added: usize,
    pub removed: usize,
}

/// One line of a change, kept, added or removed.
#[derive(Serialize, ToSchema)]
pub struct DiffLine {
    /// `kept`, `added` or `removed`.
    pub change: String,
    pub text: String,
}

/// Changed lines with three kept lines around them, numbered from 1 as in a unified diff.
#[derive(Serialize, ToSchema)]
pub struct DiffHunk {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<DiffLine>,
}

/// A version of the description with its text and what changed from the version before.
#[derive(Serialize, ToSchema)]
pub struct DescriptionVersionDetail {
    pub version: DescriptionVersion,
    /// Markdown.
    pub text: String,
    /// From the version before; from nothing for the first.
    pub hunks: Vec<DiffHunk>,
}

#[derive(Serialize, ToSchema)]
pub struct IssueDetail {
    pub issue: IssueSummary,
    /// Who prepared the issue, as `Activity::signature` for its creation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_signature: Option<Signature>,
    pub description: Description,
    pub parent: Option<IssueLink>,
    pub children: Vec<IssueSummary>,
    pub relations: Vec<Relation>,
    pub reactions: Vec<ReactionCount>,
    /// Oldest first.
    pub comments: Vec<IssueComment>,
    /// Oldest first.
    pub activity: Vec<Activity>,
    pub attachments: Vec<IssueAttachment>,
    pub code_links: Vec<CodeLink>,
    /// Oldest first.
    pub branches: Vec<IssueBranch>,
    /// Latest first.
    pub checkpoints: Vec<IssueCheckpointNote>,
    /// Past versions of the description, newest first, without their text: each one person's
    /// stretch of edits (TRK-209). `getDescriptionVersion` has the text and the change.
    pub description_versions: Vec<DescriptionVersion>,
    /// Whether the reader follows the issue: hears of its comments and status changes, and finds
    /// it under My issues, Subscribed (TRK-194).
    pub subscription: IssueFollowing,
    /// Deleted, and restorable for a while.
    pub deleted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{STATE_STARTED, STATE_TODO};

    #[test]
    fn canceled_work_does_not_count() {
        let mut progress = Progress::default();
        for kind in [STATE_TODO, STATE_STARTED, STATE_DONE, STATE_CANCELED] {
            progress.count(kind);
        }
        assert_eq!(progress, Progress { total: 3, done: 1 });
    }
}
