//! Keeping the plan: cycles, milestones and initiatives.
//! Owns: the tool router `Tracklet::upkeep_tools`, merged into the main one.
use crate::{Tracklet, given, segment};
use reqwest::Method;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct CycleListParams {
    /// Team key or id; every team when omitted.
    pub team: Option<String>,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct CycleParams {
    /// Team key or id.
    pub team: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the cycle is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// First day, YYYY-MM-DD.
    pub starts: String,
    /// Last day, YYYY-MM-DD.
    pub ends: String,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct CycleChange {
    /// Cycle id (see list_cycles), or its name when only one cycle has it.
    #[serde(skip_serializing)]
    pub cycle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// First day, YYYY-MM-DD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts: Option<String>,
    /// Last day, YYYY-MM-DD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct CycleRef {
    /// Cycle id (see list_cycles), or its name when only one cycle has it.
    pub cycle: String,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct MilestoneChange {
    /// Milestone name or id.
    #[serde(skip_serializing)]
    pub milestone: String,
    /// Its project, when several have a milestone of that name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// YYYY-MM-DD or "none".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct MilestoneRef {
    /// Milestone name or id.
    pub milestone: String,
    /// Its project, when several have a milestone of that name.
    pub project: Option<String>,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
pub(crate) struct InitiativeChange {
    /// Initiative name or id.
    #[serde(skip_serializing)]
    pub initiative: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// planned, proposed, active, completed or canceled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// "me", a user's name or id, or "none".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// YYYY-MM-DD or "none".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_date: Option<String>,
    /// Initiative to sit under, or "none".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// none, urgent, high, medium or low.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct InitiativeRef {
    /// Initiative name or id.
    pub initiative: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct InitiativeUpdatePost {
    /// Initiative name or id.
    pub initiative: String,
    /// on_track, at_risk or off_track.
    pub health: String,
    pub body: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
pub(crate) struct InitiativeMember {
    /// Initiative name or id.
    pub initiative: String,
    /// Project name or id.
    pub project: String,
}

#[tool_router(router = upkeep_tools, vis = "pub(crate)")]
impl Tracklet {
    #[tool(
        name = "list_cycles",
        description = "List cycles with their dates, number, description and progress."
    )]
    pub(crate) async fn list_cycles(
        &self,
        Parameters(p): Parameters<CycleListParams>,
    ) -> Result<String, ErrorData> {
        let q: Vec<(&str, String)> = p.team.map(|t| ("team", t)).into_iter().collect();
        self.call(Method::GET, "/api/v1/cycles", None, &q).await
    }

    #[tool(
        name = "create_cycle",
        description = "Plan a cycle for a team. Put issues in it with update_issue (cycle)."
    )]
    pub(crate) async fn create_cycle(
        &self,
        Parameters(p): Parameters<CycleParams>,
    ) -> Result<String, ErrorData> {
        self.call(Method::POST, "/api/v1/cycles", Some(given(&p)), &[])
            .await
    }

    #[tool(
        name = "update_cycle",
        description = "Change a cycle's name, description or dates."
    )]
    pub(crate) async fn update_cycle(
        &self,
        Parameters(p): Parameters<CycleChange>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/cycles/{}", segment(&p.cycle));
        self.call(Method::PATCH, &path, Some(given(&p)), &[]).await
    }

    #[tool(
        name = "delete_cycle",
        description = "Delete a cycle; its issues stay, outside any cycle."
    )]
    pub(crate) async fn delete_cycle(
        &self,
        Parameters(p): Parameters<CycleRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/cycles/{}", segment(&p.cycle));
        self.call(Method::DELETE, &path, None, &[]).await
    }

    #[tool(
        name = "update_milestone",
        description = "Change a milestone's name, description or target date, or complete it."
    )]
    pub(crate) async fn update_milestone(
        &self,
        Parameters(p): Parameters<MilestoneChange>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/milestones/{}", segment(&p.milestone));
        self.call(Method::PATCH, &path, Some(given(&p)), &[]).await
    }

    #[tool(
        name = "delete_milestone",
        description = "Delete a milestone; its issues stay in the project."
    )]
    pub(crate) async fn delete_milestone(
        &self,
        Parameters(p): Parameters<MilestoneRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/milestones/{}", segment(&p.milestone));
        let q: Vec<(&str, String)> = p.project.map(|p| ("project", p)).into_iter().collect();
        self.call(Method::DELETE, &path, None, &q).await
    }

    #[tool(
        name = "update_initiative",
        description = "Change an initiative's name, texts, status, owner, target date, parent or priority."
    )]
    pub(crate) async fn update_initiative(
        &self,
        Parameters(p): Parameters<InitiativeChange>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/initiatives/{}", segment(&p.initiative));
        self.call(Method::PATCH, &path, Some(given(&p)), &[]).await
    }

    #[tool(
        name = "remove_project_from_initiative",
        description = "Take a project out of an initiative."
    )]
    pub(crate) async fn remove_project_from_initiative(
        &self,
        Parameters(p): Parameters<InitiativeMember>,
    ) -> Result<String, ErrorData> {
        let path = format!(
            "/api/v1/initiatives/{}/projects/{}",
            segment(&p.initiative),
            segment(&p.project)
        );
        self.call(Method::DELETE, &path, None, &[]).await
    }

    #[tool(
        name = "list_initiative_updates",
        description = "Read the status updates of an initiative, newest first."
    )]
    pub(crate) async fn list_initiative_updates(
        &self,
        Parameters(p): Parameters<InitiativeRef>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/initiatives/{}/updates", segment(&p.initiative));
        self.call(Method::GET, &path, None, &[]).await
    }

    #[tool(
        name = "post_initiative_update",
        description = "Post a status update with its health on an initiative."
    )]
    pub(crate) async fn post_initiative_update(
        &self,
        Parameters(p): Parameters<InitiativeUpdatePost>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/initiatives/{}/updates", segment(&p.initiative));
        let body = json!({ "health": p.health, "body": p.body });
        self.call(Method::POST, &path, Some(body), &[]).await
    }
}
