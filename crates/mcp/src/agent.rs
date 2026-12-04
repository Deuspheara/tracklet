//! Actions that go through the server's agent gate: each is previewed, may wait for a person's
//! approval, is logged and can be undone in Tracklet.
//!
//! Owns: the fifth tool router (`Tracklet::gated_tools`), merged into the main one.
use crate::{Tracklet, segment};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct LinkParams {
    /// Issue identifier like "ENG-123".
    pub issue: String,
    /// A GitHub pull request, "owner/repository#12" or its address on GitHub, or a GitLab merge
    /// request, "group/project!12" or its address on the server's GitLab.
    pub pull_request: String,
    /// A comment to post on the pull request (GitHub only). It cannot be undone, and a person may
    /// have to approve it first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct ActionRef {
    /// The `call` id an action answered with.
    pub call: String,
}

#[tool_router(router = gated_tools, vis = "pub(crate)")]
impl Tracklet {
    #[tool(
        name = "link_pr_to_issue",
        description = "Link a pull request of a connected GitHub repository, or a merge request \
                       of a connected GitLab project, to an issue. The answer's status is \
                       \"done\", \"waiting\" (a person must approve at approve_at; ask again \
                       with get_action), \"refused\" or \"failed\". Only add a comment when asked \
                       to; GitLab merge requests take none."
    )]
    pub(crate) async fn link_pr_to_issue(
        &self,
        Parameters(p): Parameters<LinkParams>,
    ) -> Result<String, ErrorData> {
        self.call(
            reqwest::Method::POST,
            "/api/v1/ai/tools/link_pr_to_issue",
            Some(json!({ "input": p })),
            &[],
        )
        .await
    }

    #[tool(
        name = "get_action",
        description = "Where an action that was waiting for approval stands now."
    )]
    pub(crate) async fn get_action(
        &self,
        Parameters(p): Parameters<ActionRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/ai/calls/{}", segment(&p.call));
        self.call(reqwest::Method::GET, &path, None, &[]).await
    }
}
