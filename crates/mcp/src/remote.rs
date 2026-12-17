//! The same tools served to many callers at once (a server's `/mcp` endpoint): each request
//! builds a `Tracklet` for its own token. The read-only variant offers and accepts the reading
//! tools alone. A gated caller (an AI assistant signed in by OAuth) has every other tool called
//! through the server's agent gate.
//! Owns: `Remote`, `READING`. Entry points: the server's `/mcp` routes.
use crate::Tracklet;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
    PaginatedRequestParams, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::Value;
use std::sync::Arc;

/// The tools that change nothing.
pub const READING: [&str; 19] = [
    "list_teams",
    "list_labels",
    "list_members",
    "list_projects",
    "list_initiatives",
    "list_cycles",
    "list_project_updates",
    "search_issues",
    "get_issue",
    "project_changes",
    "get_description_history",
    "list_my_delegated_issues",
    "read_attachment",
    "list_views",
    "list_dashboards",
    "dashboard_options",
    "list_documents",
    "get_document",
    "list_initiative_updates",
];

/// Tools that already go through the agent gate, or only ask where a gated call stands.
const GATE: [&str; 2] = ["link_pr_to_issue", "get_action"];

/// Makes the `Tracklet` of one request from what came with it.
pub type Open =
    Arc<dyn Fn(&RequestContext<RoleServer>) -> Result<Tracklet, ErrorData> + Send + Sync>;

#[derive(Clone)]
pub struct Remote {
    open: Open,
    read_only: bool,
}

impl Remote {
    pub fn new(open: Open, read_only: bool) -> Remote {
        Remote { open, read_only }
    }

    fn offers(&self, name: &str) -> bool {
        !self.read_only || READING.contains(&name)
    }

    /// The tools this endpoint lists.
    pub fn tools(&self) -> Vec<Tool> {
        Tracklet::all_tools()
            .list_all()
            .into_iter()
            .filter(|t| self.offers(&t.name))
            .collect()
    }
}

impl ServerHandler for Remote {
    fn get_info(&self) -> ServerConfig {
        // Describes the same server as the stdio program does.
        ServerHandler::get_info(&Tracklet::detached())
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if !self.offers(&request.name) {
            return Err(ErrorData::invalid_params(
                format!("`{}` is not available on this endpoint", request.name),
                None,
            ));
        }
        let caller = (self.open)(&context)?;
        if caller.is_gated()
            && !READING.contains(&request.name.as_ref())
            && !GATE.contains(&request.name.as_ref())
        {
            let arguments = Value::Object(request.arguments.unwrap_or_default());
            let answer = caller.call_gated(&request.name, arguments).await?;
            return Ok(CallToolResult::success(vec![ContentBlock::text(answer)]).into());
        }
        let call = ToolCallContext::new(&caller, request, context);
        Tracklet::all_tools().call(call).await
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools().into_iter().find(|t| t.name == name)
    }
}
