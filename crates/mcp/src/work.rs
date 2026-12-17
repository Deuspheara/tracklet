//! Saying where one's own work on an issue stands: the branch and the checkpoint.
//! Owns: the tool router `Tracklet::work_tools`, merged into the main one.
use crate::{Tracklet, segment};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct BranchParams {
    /// Issue identifier like "ENG-123" or its UUID.
    pub issue: String,
    /// The branch you work on, as git names it, e.g. "feature/feedback-api".
    pub branch: String,
    /// "owner/repository" or "group/project", when the branch name alone could match another
    /// repository's pull requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// "uncommitted", "committed" (not pushed yet) or "pushed".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// True to remove your branch from the issue (the worktree is gone, or the work is done).
    #[serde(default)]
    pub clear: bool,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckpointParams {
    /// Issue identifier like "ENG-123" or its UUID.
    pub issue: String,
    /// The step the work stands at, at most 500 characters. Required the first time.
    pub step: Option<String>,
    /// What is left to do.
    pub next: Option<String>,
    /// What was run, and how it went.
    pub tests: Option<String>,
    /// What was not verified.
    pub not_verified: Option<String>,
    /// The pull or merge request, an https address.
    pub pr_url: Option<String>,
    /// A screenshot, an https address.
    pub capture_url: Option<String>,
    /// True to remove your checkpoint (the work is finished or dropped).
    #[serde(default)]
    pub clear: bool,
}

#[tool_router(router = work_tools, vis = "pub(crate)")]
impl Tracklet {
    #[tool(
        name = "set_issue_branch",
        description = "Say which git branch you work on for an issue, and how far it has got: call it when you create the branch or worktree (status \"uncommitted\"), after committing (\"committed\") and after pushing (\"pushed\"), and with clear=true when the worktree is removed. Each person or agent has one branch per issue. The issue then shows the branch with a chip that turns to \"PR open\", \"Merged\" or \"Closed\" by itself once a pull request of that branch is linked. Never send a local path: it is refused."
    )]
    pub(crate) async fn set_issue_branch(
        &self,
        Parameters(p): Parameters<BranchParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/issues/{}/branch", segment(&p.issue));
        if p.clear {
            return self.call(reqwest::Method::DELETE, &path, None, &[]).await;
        }
        let mut body = json!({ "branch": p.branch });
        if let Some(r) = p.repository {
            body["repository"] = json!(r);
        }
        if let Some(s) = p.status {
            body["status"] = json!(s);
        }
        self.call(reqwest::Method::PUT, &path, Some(body), &[])
            .await
    }

    #[tool(
        name = "set_issue_checkpoint",
        description = "Note where you stand on an issue and what shows it, so that you or another session can take the work up without doing it again: call it after each step, with what is left, the tests run and their result, what you did not verify, and links to the pull request and a screenshot. A field left out stays as it was, an empty one is cleared, and clear=true removes your checkpoint. Read it back with get_issue (checkpoints) before resuming a task."
    )]
    pub(crate) async fn set_issue_checkpoint(
        &self,
        Parameters(p): Parameters<CheckpointParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/issues/{}/checkpoint", segment(&p.issue));
        if p.clear {
            return self.call(reqwest::Method::DELETE, &path, None, &[]).await;
        }
        let mut body = json!({});
        for (field, value) in [
            ("step", p.step),
            ("next", p.next),
            ("tests", p.tests),
            ("not_verified", p.not_verified),
            ("pr_url", p.pr_url),
            ("capture_url", p.capture_url),
        ] {
            if let Some(v) = value {
                body[field] = json!(v);
            }
        }
        self.call(reqwest::Method::PUT, &path, Some(body), &[])
            .await
    }
}
