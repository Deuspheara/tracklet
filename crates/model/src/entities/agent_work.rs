//! What a person or an agent says of their own work on an issue: the branch and the checkpoint.
//! Owns: `IssueWorkspace`, `IssueCheckpoint`.
use super::*;

// The branch a person (an agent, mostly) works on for an issue, with how far the work has got, as
// that person says (`WORKSPACE_*` in `workspace`). One row per issue and person, id =
// `issue_workspace_id(issue, user)`. Written only by the server's API; no local path is kept
// (TRK-208). Appended last, so builds without it never receive it.
entity!(IssueWorkspace, IssueWorkspace, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    user_id: Uuid, Some(K::User), true; branch: String, None, false; repo: String, None, false;
    status: i64, None, false; created_at: i64, None, false; updated_at: i64, None, false;
});

// Where a person (an agent, mostly) stands on an issue and what shows it (TRK-445), as they say
// it. One row per issue and person, id = `issue_checkpoint_id(issue, user)`; an empty text is
// none. Written only by the server's API. Appended last, so builds without it never receive it.
entity!(IssueCheckpoint, IssueCheckpoint, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    user_id: Uuid, Some(K::User), true; step: String, None, false; next: String, None, false;
    tests: String, None, false; not_verified: String, None, false; pr_url: String, None, false;
    capture_url: String, None, false; created_at: i64, None, false; updated_at: i64, None, false;
});
