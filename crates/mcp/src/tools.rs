//! Relations, archive and delete, project changes and updates, and reading files.
//! Owns: the second tool router (`Tracklet::more_tools`), merged into the main one.
use crate::{Tracklet, segment};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct RelationParams {
    /// Issue identifier like "ENG-123" or its UUID.
    pub issue: String,
    /// blocks, blocked_by, related or duplicate_of (which also closes the issue).
    pub kind: String,
    /// The other issue.
    pub other: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct UnrelateParams {
    pub issue: String,
    /// The issue to separate it from.
    pub other: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct PutAwayParams {
    /// Issue identifier like "ENG-123" or its UUID.
    pub issue: String,
    /// Bring it back instead.
    pub restore: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct ProjectChange {
    /// Project name or id.
    pub project: String,
    pub name: Option<String>,
    pub summary: Option<String>,
    /// backlog, planned, in_progress, completed or canceled.
    pub status: Option<String>,
    /// YYYY-MM-DD or "none".
    pub start_date: Option<String>,
    /// YYYY-MM-DD or "none".
    pub target_date: Option<String>,
    /// "me", a user's name or id, or "none".
    pub lead_id: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct ProjectRef {
    /// Project name or id.
    pub project: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct UpdatePost {
    /// Project name or id.
    pub project: String,
    /// on_track, at_risk or off_track.
    pub health: String,
    pub body: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct FileRef {
    /// Attachment id (see the attachments of get_issue).
    pub attachment: String,
}

/// A file as an MCP result: text as text, pictures as pictures, anything else described.
fn file_result(reply: &str) -> CallToolResult {
    let j: Value = serde_json::from_str(reply).unwrap_or_default();
    let (name, kind) = (
        j["filename"].as_str().unwrap_or("file"),
        j["content_type"].as_str().unwrap_or(""),
    );
    let size = j["size"].as_i64().unwrap_or(0);
    let about = format!("{name} ({kind}, {size} bytes)");
    let content = if let Some(text) = j["text"].as_str() {
        let cut = if j["truncated"] == json!(true) {
            " (cut)"
        } else {
            ""
        };
        vec![ContentBlock::text(format!("{about}{cut}\n\n{text}"))]
    } else if let Some(data) = j["base64"].as_str().filter(|_| kind.starts_with("image/")) {
        vec![ContentBlock::text(about), ContentBlock::image(data, kind)]
    } else {
        vec![ContentBlock::text(format!(
            "{about}: this kind of file cannot be shown here"
        ))]
    };
    CallToolResult::success(content)
}

#[tool_router(router = more_tools, vis = "pub(crate)")]
impl Tracklet {
    async fn post_json(&self, path: String, body: Value) -> Result<String, ErrorData> {
        self.call(reqwest::Method::POST, &path, Some(body), &[])
            .await
    }

    #[tool(
        name = "relate_issues",
        description = "Relate two issues: blocks, blocked_by, related or duplicate_of."
    )]
    pub(crate) async fn relate_issues(
        &self,
        Parameters(p): Parameters<RelationParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/issues/{}/relations", segment(&p.issue));
        self.post_json(path, json!({ "kind": p.kind, "other": p.other }))
            .await
    }

    #[tool(
        name = "unrelate_issues",
        description = "Remove the relation between two issues."
    )]
    pub(crate) async fn unrelate_issues(
        &self,
        Parameters(p): Parameters<UnrelateParams>,
    ) -> Result<String, ErrorData> {
        let path = format!(
            "/api/v1/issues/{}/relations/{}",
            segment(&p.issue),
            segment(&p.other)
        );
        self.call(reqwest::Method::DELETE, &path, None, &[]).await
    }

    #[tool(
        name = "archive_issue",
        description = "Archive an issue, or restore an archived or deleted one."
    )]
    pub(crate) async fn archive_issue(
        &self,
        Parameters(p): Parameters<PutAwayParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/issues/{}/archive", segment(&p.issue));
        let restore = p.restore.unwrap_or(false);
        self.post_json(path, json!({ "restore": restore })).await
    }

    #[tool(
        name = "delete_issue",
        description = "Delete an issue (it can be restored for 30 days), or restore it."
    )]
    pub(crate) async fn delete_issue(
        &self,
        Parameters(p): Parameters<PutAwayParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/issues/{}/trash", segment(&p.issue));
        let restore = p.restore.unwrap_or(false);
        self.post_json(path, json!({ "restore": restore })).await
    }

    #[tool(
        name = "update_project",
        description = "Change a project's name, summary, status, dates or lead."
    )]
    pub(crate) async fn update_project(
        &self,
        Parameters(p): Parameters<ProjectChange>,
    ) -> Result<String, ErrorData> {
        let mut body = json!({});
        for (k, v) in [
            ("name", p.name),
            ("summary", p.summary),
            ("status", p.status),
            ("start_date", p.start_date),
            ("target_date", p.target_date),
            ("lead_id", p.lead_id),
        ] {
            if let Some(v) = v {
                body[k] = json!(v);
            }
        }
        let path = format!("/api/v1/projects/{}", segment(&p.project));
        self.call(reqwest::Method::PATCH, &path, Some(body), &[])
            .await
    }

    #[tool(
        name = "list_project_updates",
        description = "Read the status updates of a project, newest first."
    )]
    pub(crate) async fn list_project_updates(
        &self,
        Parameters(p): Parameters<ProjectRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/projects/{}/updates", segment(&p.project));
        self.call(reqwest::Method::GET, &path, None, &[]).await
    }

    #[tool(
        name = "post_project_update",
        description = "Post a status update with its health on a project."
    )]
    pub(crate) async fn post_project_update(
        &self,
        Parameters(p): Parameters<UpdatePost>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/projects/{}/updates", segment(&p.project));
        self.post_json(path, json!({ "health": p.health, "body": p.body }))
            .await
    }

    #[tool(
        name = "read_attachment",
        description = "Read a file attached to an issue: text and images, up to 5 MB."
    )]
    pub(crate) async fn read_attachment(
        &self,
        Parameters(p): Parameters<FileRef>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = format!("/api/v1/attachments/{}", segment(&p.attachment));
        let reply = self.call(reqwest::Method::GET, &path, None, &[]).await?;
        Ok(file_result(&reply))
    }
}
