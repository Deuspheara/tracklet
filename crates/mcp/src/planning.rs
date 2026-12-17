//! Saved views, dashboards and documents.
//! Owns: the tool router `Tracklet::planning_tools`, merged into the main one.
use crate::{Tracklet, given, segment};
use reqwest::Method;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// One condition of a saved view.
#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct Condition {
    /// status, priority, assignee, creator, delegate, subscriber, label, project, milestone,
    /// cycle, team, estimate, time_in_status, due, relation, links, created, completed or title.
    pub field: String,
    /// is (default), is_not, any, all or none. For created and completed, is means since the
    /// date and is_not before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub op: Option<String>,
    /// Names or ids ("me" and "none" work where they make sense); status: backlog, todo,
    /// started, done, canceled; priority: none, urgent, high, medium, low; due: overdue,
    /// today, week, none; relation: blocked, blocking, related, duplicate, parent, sub, none;
    /// links: pull_request, file, none; created and completed: 1d, 1w, 1m, 3m, 1y or
    /// YYYY-MM-DD; estimate and time_in_status (days): a number.
    pub values: Vec<String>,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct ViewParams {
    /// To change a view: its name or id.
    #[serde(skip_serializing)]
    pub view: Option<String>,
    /// Required for a new view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Team key or id, or "none" for the whole workspace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Seen by everyone (the default); false keeps it to this agent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared: Option<bool>,
    /// Replaces the conditions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Vec<Condition>>,
    /// Match "all" (default) or "any" of the conditions.
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub matching: Option<String>,
    /// status, assignee, project, priority, cycle, label, parent, team, milestone or none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    /// priority, updated, time_in_status, created, due, title or manual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_by: Option<String>,
    /// Which completed issues show: all, week, month or none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<String>,
    /// list or board.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct ViewRef {
    /// View name or id.
    pub view: String,
}

/// One chart of a dashboard.
#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct Tile {
    /// columns (a breakdown, the default), trend (created and completed over time) or number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// count (default), estimate, lead_time or cycle_time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measure: Option<String>,
    /// What the columns are: status (default), assignee, priority, label, project, cycle, team.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slice: Option<String>,
    /// What each column is split by (same values as slice).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segment: Option<String>,
    /// Count only this team's issues (key or id). At most one of team, project and view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Count only this project's issues.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Count only the issues a shared saved view lists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct DashboardParams {
    /// To change a dashboard: its name or id.
    #[serde(skip_serializing)]
    pub dashboard: Option<String>,
    /// Required for a new dashboard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The charts, in order; they replace the ones there. A new dashboard without them gets
    /// the app's four starting charts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiles: Option<Vec<Tile>>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct DashboardRef {
    /// Dashboard name or id.
    pub dashboard: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct DocumentQuery {
    /// Text to look for in titles and content.
    pub query: Option<String>,
    /// Team key or id.
    pub team: Option<String>,
    /// Project name or id.
    pub project: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct DocumentRef {
    /// Document title or id.
    pub document: String,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct NewDocument {
    pub title: String,
    /// Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Team key or id; without one, the issue's or the project's team.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Project name or id to show it on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Issue to show it on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    /// Make it a template new documents start from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<bool>,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct DocumentChange {
    /// Document title or id.
    #[serde(skip_serializing)]
    pub document: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Markdown that replaces the whole text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Project name or id, or "none".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct DocumentPutAway {
    /// Document title or id (an archived one only by id).
    pub document: String,
    /// Bring it back instead.
    pub restore: Option<bool>,
}

/// The row an update names, or why it cannot be one.
fn named(which: &Option<String>, what: &str) -> Result<String, ErrorData> {
    which.as_deref().map(segment).ok_or_else(|| {
        ErrorData::invalid_params(format!("say which {what} to change (`{what}`)"), None)
    })
}

#[tool_router(router = planning_tools, vis = "pub(crate)")]
impl Tracklet {
    #[tool(
        name = "list_views",
        description = "List saved views (a filter with a layout): shared ones and this agent's own."
    )]
    pub(crate) async fn list_views(&self) -> Result<String, ErrorData> {
        self.call(Method::GET, "/api/v1/views", None, &[]).await
    }

    #[tool(
        name = "create_view",
        description = "Save a view: a filter and how its issues are laid out. Shared unless said otherwise."
    )]
    pub(crate) async fn create_view(
        &self,
        Parameters(p): Parameters<ViewParams>,
    ) -> Result<String, ErrorData> {
        self.call(Method::POST, "/api/v1/views", Some(given(&p)), &[])
            .await
    }

    #[tool(
        name = "update_view",
        description = "Change a saved view's name, sharing, conditions or layout."
    )]
    pub(crate) async fn update_view(
        &self,
        Parameters(p): Parameters<ViewParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/views/{}", named(&p.view, "view")?);
        self.call(Method::PATCH, &path, Some(given(&p)), &[]).await
    }

    #[tool(name = "delete_view", description = "Delete a saved view.")]
    pub(crate) async fn delete_view(
        &self,
        Parameters(p): Parameters<ViewRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/views/{}", segment(&p.view));
        self.call(Method::DELETE, &path, None, &[]).await
    }

    #[tool(
        name = "list_dashboards",
        description = "List dashboards and the charts on each."
    )]
    pub(crate) async fn list_dashboards(&self) -> Result<String, ErrorData> {
        self.call(Method::GET, "/api/v1/dashboards", None, &[])
            .await
    }

    #[tool(
        name = "dashboard_options",
        description = "What a chart can be made of: the kinds, measures and slices allowed, and \
                       the teams, projects and shared views one can be narrowed to. Read this \
                       before creating or changing a dashboard."
    )]
    pub(crate) async fn dashboard_options(&self) -> Result<String, ErrorData> {
        self.call(Method::GET, "/api/v1/dashboard-options", None, &[])
            .await
    }

    #[tool(
        name = "create_dashboard",
        description = "Create a dashboard of charts, seen by the whole workspace. Charts count issues live."
    )]
    pub(crate) async fn create_dashboard(
        &self,
        Parameters(p): Parameters<DashboardParams>,
    ) -> Result<String, ErrorData> {
        self.call(Method::POST, "/api/v1/dashboards", Some(given(&p)), &[])
            .await
    }

    #[tool(
        name = "update_dashboard",
        description = "Rename a dashboard or replace its charts."
    )]
    pub(crate) async fn update_dashboard(
        &self,
        Parameters(p): Parameters<DashboardParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/dashboards/{}", named(&p.dashboard, "dashboard")?);
        self.call(Method::PATCH, &path, Some(given(&p)), &[]).await
    }

    #[tool(name = "delete_dashboard", description = "Delete a dashboard.")]
    pub(crate) async fn delete_dashboard(
        &self,
        Parameters(p): Parameters<DashboardRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/dashboards/{}", segment(&p.dashboard));
        self.call(Method::DELETE, &path, None, &[]).await
    }

    #[tool(
        name = "list_documents",
        description = "List documents (without their text), filtered by text, team or project."
    )]
    pub(crate) async fn list_documents(
        &self,
        Parameters(p): Parameters<DocumentQuery>,
    ) -> Result<String, ErrorData> {
        let q: Vec<(&str, String)> = [("q", p.query), ("team", p.team), ("project", p.project)]
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| (k, v)))
            .collect();
        self.call(Method::GET, "/api/v1/documents", None, &q).await
    }

    #[tool(name = "get_document", description = "Read a document (markdown).")]
    pub(crate) async fn get_document(
        &self,
        Parameters(p): Parameters<DocumentRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/documents/{}", segment(&p.document));
        self.call(Method::GET, &path, None, &[]).await
    }

    #[tool(
        name = "create_document",
        description = "Write a document (markdown), on a team, project or issue."
    )]
    pub(crate) async fn create_document(
        &self,
        Parameters(p): Parameters<NewDocument>,
    ) -> Result<String, ErrorData> {
        self.call(Method::POST, "/api/v1/documents", Some(given(&p)), &[])
            .await
    }

    #[tool(
        name = "update_document",
        description = "Change a document's title, text or project. The text is replaced whole: read it first."
    )]
    pub(crate) async fn update_document(
        &self,
        Parameters(p): Parameters<DocumentChange>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/documents/{}", segment(&p.document));
        self.call(Method::PATCH, &path, Some(given(&p)), &[]).await
    }

    #[tool(
        name = "archive_document",
        description = "Archive a document, or restore an archived one."
    )]
    pub(crate) async fn archive_document(
        &self,
        Parameters(p): Parameters<DocumentPutAway>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/documents/{}/archive", segment(&p.document));
        let body = json!({ "restore": p.restore.unwrap_or(false) });
        self.call(Method::POST, &path, Some(body), &[]).await
    }
}
