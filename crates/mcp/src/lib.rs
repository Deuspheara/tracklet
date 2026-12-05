//! Tracklet MCP tools: let AI agents work the issue tracker through the public API.
//!
//! The stdio program (`main.rs`) is configured with environment variables:
//!   TRACKLET_URL        server base URL (default http://localhost:8080)
//!   TRACKLET_TOKEN      an agent or personal API token (required)
//!   TRACKLET_WORKSPACE  workspace id (optional for workspace-scoped tokens)
//! A server offers the same tools over HTTP (`remote`).
//!
//! Every change goes through the same mutation pipeline as the desktop app (permissions, history,
//! notifications), so it shows up live in every connected client, tagged with an agent badge.
use rmcp::{ErrorData, handler::server::wrapper::Parameters, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

mod agent;
mod api;
mod planning;
mod remote;
#[cfg(test)]
mod tests;
mod tools;
mod upkeep;

pub use api::{Api, ApiReply, ApiRequest, HttpApi};

/// Every tool as it is listed to a client: its name, what it does and the schema of its input.
pub fn catalog() -> Vec<(String, String, Value)> {
    Tracklet::all_tools()
        .list_all()
        .into_iter()
        .map(|t| {
            (
                t.name.to_string(),
                t.description.map(|d| d.to_string()).unwrap_or_default(),
                Value::Object((*t.input_schema).clone()),
            )
        })
        .collect()
}
pub use remote::{Open, READING, Remote};
pub use reqwest::Method;

/// The tools, acting as one caller.
#[derive(Clone)]
pub struct Tracklet {
    api: Arc<dyn Api>,
    workspace: Option<String>,
    /// Every change goes through the server's agent gate (an AI assistant signed in by OAuth).
    gated: bool,
}

/// The fields that were given, as a request body.
fn given<T: Serialize>(params: &T) -> Value {
    serde_json::to_value(params).unwrap_or_else(|_| json!({}))
}

/// `text` as one segment of a URL path.
fn segment(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Tracklet {
    pub fn new(api: Arc<dyn Api>, workspace: Option<String>) -> Self {
        Tracklet {
            api,
            workspace,
            gated: false,
        }
    }

    /// The same, with every writing tool called through the server's agent gate
    /// (`/api/v1/ai/tools/{tool}`): previewed, counted, approved when needed, undoable.
    pub fn gated(mut self) -> Self {
        self.gated = true;
        self
    }

    /// Whether writing tools go through the agent gate.
    pub fn is_gated(&self) -> bool {
        self.gated
    }

    /// Call `tool` with `arguments` through the agent gate: the answer says whether it was
    /// done, waits for a person, or was refused.
    pub async fn call_gated(&self, tool: &str, arguments: Value) -> Result<String, ErrorData> {
        let path = format!("/api/v1/ai/tools/{}", segment(tool));
        self.call(
            reqwest::Method::POST,
            &path,
            Some(json!({ "input": arguments })),
            &[],
        )
        .await
    }

    pub fn from_env() -> anyhow::Result<Self> {
        let token = std::env::var("TRACKLET_TOKEN")
            .map_err(|_| anyhow::anyhow!("TRACKLET_TOKEN is required"))?;
        let api = HttpApi {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()?,
            base: std::env::var("TRACKLET_URL")
                .unwrap_or_else(|_| "http://localhost:8080".into())
                .trim_end_matches('/')
                .to_string(),
            token,
        };
        let workspace = std::env::var("TRACKLET_WORKSPACE")
            .ok()
            .filter(|s| !s.is_empty());
        Ok(Tracklet::new(Arc::new(api), workspace))
    }

    /// One that reaches no server: enough to describe the tools.
    fn detached() -> Self {
        struct Nowhere;
        impl Api for Nowhere {
            fn send(&self, _: ApiRequest) -> ApiReply {
                Box::pin(async { Err("no server".to_string()) })
            }
        }
        Tracklet::new(Arc::new(Nowhere), None)
    }

    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        mut body: Option<Value>,
        query: &[(&str, String)],
    ) -> Result<String, ErrorData> {
        let mut q: Vec<(String, String)> = query
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        if let Some(ws) = &self.workspace {
            q.push(("workspace".into(), ws.clone()));
            if let Some(Value::Object(m)) = body.as_mut() {
                m.insert("workspace".into(), json!(ws));
            }
        }
        let request = ApiRequest {
            method,
            path: path.to_string(),
            query: q,
            body,
        };
        let (status, text) =
            self.api.send(request).await.map_err(|e| {
                ErrorData::internal_error(format!("cannot reach Tracklet: {e}"), None)
            })?;
        if (200..300).contains(&status) {
            Ok(text)
        } else {
            // Surface the server's message so the agent can correct itself.
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or(text);
            Err(ErrorData::invalid_params(
                format!("Tracklet returned {status}: {msg}"),
                None,
            ))
        }
    }
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct SearchParams {
    /// Text to look for in titles, descriptions and comments.
    query: Option<String>,
    /// Workflow state name, e.g. "In Progress".
    state: Option<String>,
    /// Team key or id, e.g. "ENG".
    team: Option<String>,
    /// Only issues assigned to this user id: the person responsible (see list_members).
    assignee_id: Option<String>,
    /// Only issues delegated to this agent: its id or name, "me" for the issues delegated to you,
    /// or "none" for issues no agent works on.
    delegate: Option<String>,
    /// Maximum results (default 50, max 200).
    limit: Option<u32>,
    /// Project name or id, or "none".
    project: Option<String>,
    /// Label name or id.
    label: Option<String>,
    /// "current", a cycle number, name or id, or "none".
    cycle: Option<String>,
    /// Leave out done and canceled issues.
    open: Option<bool>,
}

/// A number, or "none" to clear the field.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
enum NumberOrNone {
    Number(i64),
    Word(String),
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct MembersParams {
    /// "people" or "agents"; both when left out.
    kind: Option<String>,
    /// Only members whose name or email contains this, ignoring case.
    name: Option<String>,
}

/// The server's `members` answer, cut down to people or agents and to a name. An answer of
/// another shape is passed on as it is.
fn members_matching(text: &str, agents: Option<bool>, name: Option<&str>) -> String {
    let Ok(mut answer) = serde_json::from_str::<Value>(text) else {
        return text.to_string();
    };
    let Some(members) = answer["members"].as_array_mut() else {
        return text.to_string();
    };
    let name = name
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty());
    members.retain(|m| {
        let kind_fits = agents.is_none_or(|a| m["is_agent"].as_bool() == Some(a));
        let name_fits = name.as_ref().is_none_or(|n| {
            ["name", "email"].iter().any(|f| {
                m[f].as_str()
                    .is_some_and(|v| v.to_lowercase().contains(n.as_str()))
            })
        });
        kind_fits && name_fits
    });
    answer.to_string()
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct IssueRef {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct CreateParams {
    /// Team key (e.g. "ENG") or id.
    team: String,
    title: String,
    description: Option<String>,
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    priority: Option<i64>,
    /// State name or id; defaults to the team's Todo state.
    state: Option<String>,
    /// The person responsible (a human; see list_members). Leave it to the people: an agent sets
    /// itself as the delegate instead.
    assignee_id: Option<String>,
    /// The agent doing the work: an agent's user id (see list_members), or "me" to take it on
    /// yourself. A person here is refused.
    delegate_agent_id: Option<String>,
    /// Project name or id (see list_projects).
    project: Option<String>,
    /// Milestone name or id inside that project.
    milestone: Option<String>,
    /// Label names or ids.
    labels: Option<Vec<String>>,
    /// Points on the team's estimate scale.
    estimate: Option<i64>,
    /// YYYY-MM-DD.
    due_date: Option<String>,
    /// The issue this one is a part of, e.g. "ENG-12".
    parent: Option<String>,
    /// "current", a cycle number, name or id (see list_cycles).
    cycle: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct UpdateParams {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
    title: Option<String>,
    description: Option<String>,
    priority: Option<i64>,
    state: Option<String>,
    /// The person responsible: a user id (see list_members), or "none" to unassign. Leave it to
    /// the people: an agent sets itself as the delegate instead.
    assignee_id: Option<String>,
    /// The agent doing the work: an agent's user id (see list_members), "me" to take it on
    /// yourself, or "none" to clear it. A person here is refused.
    delegate_agent_id: Option<String>,
    /// Replace the issue's labels with these label ids (see list_labels).
    label_ids: Option<Vec<String>>,
    /// Replace the issue's labels, by name or id.
    labels: Option<Vec<String>>,
    /// Add these labels (name or id) and keep the others; no need to send the whole list.
    /// Merged on the server, so a label someone else adds at the same time is kept.
    add_labels: Option<Vec<String>>,
    /// Take these labels (name or id) off and keep the others. Merged like add_labels.
    remove_labels: Option<Vec<String>>,
    /// Project name or id, or "none".
    project: Option<String>,
    /// Milestone name or id inside the project, or "none".
    milestone: Option<String>,
    /// "current", a cycle number, name or id (see list_cycles), or "none".
    cycle: Option<String>,
    /// Points on the team's estimate scale, or "none".
    estimate: Option<NumberOrNone>,
    /// YYYY-MM-DD or "none".
    due_date: Option<String>,
    /// The issue this one is a part of, or "none".
    parent: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct ProjectParams {
    name: String,
    summary: Option<String>,
    /// backlog, planned (default), in_progress, completed or canceled.
    status: Option<String>,
    /// Team key or id the project belongs to.
    team: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct InitiativeParams {
    name: String,
    summary: Option<String>,
    description: Option<String>,
    /// planned (default), proposed, active, completed or canceled.
    status: Option<String>,
    /// Project names or ids to include (see list_projects).
    projects: Option<Vec<String>>,
    /// Name or id of the initiative this one sits under.
    parent: Option<String>,
    /// none (default), urgent, high, medium or low.
    priority: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct InitiativeProjectParams {
    /// Initiative name or id (see list_initiatives).
    initiative: String,
    /// Project name or id.
    project: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct MilestoneParams {
    /// Project name or id.
    project: String,
    name: String,
    description: Option<String>,
    /// YYYY-MM-DD.
    target_date: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct LabelParams {
    name: String,
    /// Hex colour such as "#5b6ee1".
    color: Option<String>,
}

/// A request body from the fields that were given.
fn body_of(pairs: Vec<(&str, Option<String>)>) -> Value {
    let mut body = json!({});
    for (k, v) in pairs {
        if let Some(v) = v {
            body[k] = json!(v);
        }
    }
    body
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct CommentParams {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
    /// Comment text.
    body: String,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct BranchParams {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
    /// The branch you work on, as git names it, e.g. "feature/feedback-api".
    branch: String,
    /// "owner/repository" or "group/project", when the branch name alone could match another
    /// repository's pull requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repository: Option<String>,
    /// "uncommitted", "committed" (not pushed yet) or "pushed".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    /// True to remove your branch from the issue (the worktree is gone, or the work is done).
    #[serde(default)]
    clear: bool,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct SubscriptionParams {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
    /// True to hear of the issue's comments and status changes; false to stop, even for an issue
    /// you created or are assigned. Required unless `clear` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    subscribed: Option<bool>,
    /// True to drop your choice: you then follow what you created or are assigned (comment and
    /// status notifications), and see in your Subscribed list what you commented on or were
    /// notified about too.
    #[serde(default)]
    clear: bool,
}

/// Which issues a bulk update picks, as search_issues filters them.
#[derive(Deserialize, Serialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct BulkFilter {
    /// Text to look for in titles, descriptions and comments.
    #[serde(
        default,
        rename(serialize = "q"),
        skip_serializing_if = "Option::is_none"
    )]
    query: Option<String>,
    /// Workflow state name, e.g. "In Progress".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    /// Team key or id, e.g. "ENG".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    team: Option<String>,
    /// Only issues assigned to this user id.
    #[serde(
        default,
        rename(serialize = "assignee"),
        skip_serializing_if = "Option::is_none"
    )]
    assignee_id: Option<String>,
    /// An agent's id or name, "me" or "none".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delegate: Option<String>,
    /// Project name or id, or "none".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    /// Label name or id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// "current", a cycle number, name or id, or "none".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cycle: Option<String>,
    /// Leave out done and canceled issues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    open: Option<bool>,
}

/// The change a bulk update makes to every issue it picks. No title or description.
#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct BulkPatch {
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    priority: Option<i64>,
    /// State name, looked up in each issue's own team.
    state: Option<String>,
    /// The person responsible: a user id (see list_members), or "none" to unassign.
    assignee_id: Option<String>,
    /// The agent doing the work: an agent's user id, "me", or "none".
    delegate_agent_id: Option<String>,
    /// Replace the labels, by name or id.
    labels: Option<Vec<String>>,
    /// Add these labels (name or id) and keep the others.
    add_labels: Option<Vec<String>>,
    /// Take these labels (name or id) off and keep the others.
    remove_labels: Option<Vec<String>>,
    /// Project name or id, or "none".
    project: Option<String>,
    /// Milestone name or id inside the project, or "none".
    milestone: Option<String>,
    /// "current", a cycle number, name or id, or "none".
    cycle: Option<String>,
    /// Points on the team's estimate scale, or "none".
    estimate: Option<NumberOrNone>,
    /// YYYY-MM-DD or "none".
    due_date: Option<String>,
    /// The issue they are a part of, or "none".
    parent: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct BulkParams {
    /// Pick the issues by search filters. Give exactly one of filter, view and issues.
    filter: Option<BulkFilter>,
    /// Pick the issues a saved view shows: its name or id (see list_views).
    view: Option<String>,
    /// Pick these issues: identifiers like "ENG-12" or ids.
    issues: Option<Vec<String>>,
    /// The change to make to each of them.
    patch: BulkPatch,
    /// False (the default): change nothing, answer which issues match and what would change.
    /// True: make the change; `expect` is then required.
    #[serde(default)]
    confirm: bool,
    /// The `matched` count of the dry run. If another number matches by now, nothing is changed.
    expect: Option<u64>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct HistoryParams {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
    /// A version's number (1 is the oldest kept), "latest", or its id. Leave out to list them.
    version: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
#[serde(deny_unknown_fields)]
struct ChangesParams {
    /// Project name or id (see list_projects).
    project: String,
    /// From when: "24h", "7d", a date "YYYY-MM-DD", "YYYY-MM-DDTHH:MMZ", or milliseconds since
    /// 1970. The last 24 hours when left out.
    since: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema, Default)]
struct MoveParams {
    /// Issue identifier like "ENG-123" or its UUID.
    issue: String,
    /// Target state name (e.g. "In Progress", "Done") or id.
    state: String,
}

impl Tracklet {
    /// A delegate as sent: "me" becomes this token's own user id, read from `/api/v1/me`.
    async fn delegate_id(&self, v: &Option<String>) -> Result<Option<Value>, ErrorData> {
        match v.as_deref().map(str::trim) {
            Some(me) if me.eq_ignore_ascii_case("me") => {
                let text = self
                    .call(reqwest::Method::GET, "/api/v1/me", None, &[])
                    .await?;
                let id = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|j| j["user"]["id"].as_str().map(str::to_string))
                    .ok_or_else(|| ErrorData::internal_error("no user id in /api/v1/me", None))?;
                Ok(Some(json!(id)))
            }
            _ => Ok(opt_id(v)),
        }
    }
}

fn opt_id(v: &Option<String>) -> Option<Value> {
    v.as_ref().map(|s| {
        if s.eq_ignore_ascii_case("none") {
            Value::Null
        } else {
            json!(s)
        }
    })
}

#[rmcp::tool_handler(router = Tracklet::all_tools())]
impl rmcp::ServerHandler for Tracklet {}

impl Tracklet {
    /// Every tool: filing and planning here, the rest in `tools`.
    pub(crate) fn all_tools() -> rmcp::handler::server::router::tool::ToolRouter<Tracklet> {
        Self::tool_router()
            + Self::more_tools()
            + Self::planning_tools()
            + Self::upkeep_tools()
            + Self::gated_tools()
    }
}

#[tool_router(vis = "pub(crate)")]
impl Tracklet {
    #[tool(
        name = "list_teams",
        description = "List teams with their workflow states (use the state names with move_state / create_issue)."
    )]
    async fn list_teams(&self) -> Result<String, ErrorData> {
        self.call(reqwest::Method::GET, "/api/v1/teams", None, &[])
            .await
    }

    #[tool(
        name = "list_labels",
        description = "List the labels you can apply to issues (ids and names)."
    )]
    async fn list_labels(&self) -> Result<String, ErrorData> {
        self.call(reqwest::Method::GET, "/api/v1/labels", None, &[])
            .await
    }

    #[tool(
        name = "list_members",
        description = "List the workspace's members, people and agents, with their ids (for assignee_id and delegate_agent_id). Optionally only people or only agents, or only those whose name or email contains some text."
    )]
    async fn list_members(
        &self,
        Parameters(p): Parameters<MembersParams>,
    ) -> Result<String, ErrorData> {
        let agents = match p.kind.as_deref().map(str::trim) {
            None | Some("") | Some("all") => None,
            Some("people") => Some(false),
            Some("agents") => Some(true),
            Some(other) => {
                return Err(ErrorData::invalid_params(
                    format!("kind is \"people\" or \"agents\", not \"{other}\""),
                    None,
                ));
            }
        };
        let text = self
            .call(reqwest::Method::GET, "/api/v1/members", None, &[])
            .await?;
        Ok(members_matching(&text, agents, p.name.as_deref()))
    }

    #[tool(
        name = "list_projects",
        description = "List projects with their status, milestones and issue progress."
    )]
    async fn list_projects(&self) -> Result<String, ErrorData> {
        self.call(reqwest::Method::GET, "/api/v1/projects", None, &[])
            .await
    }

    #[tool(name = "create_project", description = "Create a project.")]
    async fn create_project(
        &self,
        Parameters(p): Parameters<ProjectParams>,
    ) -> Result<String, ErrorData> {
        let body = body_of(vec![
            ("name", Some(p.name)),
            ("summary", p.summary),
            ("status", p.status),
            ("team", p.team),
        ]);
        self.call(reqwest::Method::POST, "/api/v1/projects", Some(body), &[])
            .await
    }

    #[tool(
        name = "list_initiatives",
        description = "List initiatives (goals above projects) with their projects, parent, priority, status, health and issue progress."
    )]
    async fn list_initiatives(&self) -> Result<String, ErrorData> {
        self.call(reqwest::Method::GET, "/api/v1/initiatives", None, &[])
            .await
    }

    #[tool(
        name = "create_initiative",
        description = "Create an initiative, optionally with projects in it."
    )]
    async fn create_initiative(
        &self,
        Parameters(p): Parameters<InitiativeParams>,
    ) -> Result<String, ErrorData> {
        let mut body = body_of(vec![
            ("name", Some(p.name)),
            ("summary", p.summary),
            ("description", p.description),
            ("status", p.status),
            ("parent", p.parent),
            ("priority", p.priority),
        ]);
        if let Some(projects) = p.projects {
            body["projects"] = json!(projects);
        }
        self.call(
            reqwest::Method::POST,
            "/api/v1/initiatives",
            Some(body),
            &[],
        )
        .await
    }

    #[tool(
        name = "add_project_to_initiative",
        description = "Put a project in an initiative."
    )]
    async fn add_project_to_initiative(
        &self,
        Parameters(p): Parameters<InitiativeProjectParams>,
    ) -> Result<String, ErrorData> {
        let body = body_of(vec![
            ("initiative", Some(p.initiative)),
            ("project", Some(p.project)),
        ]);
        self.call(
            reqwest::Method::POST,
            "/api/v1/initiatives/projects",
            Some(body),
            &[],
        )
        .await
    }

    #[tool(
        name = "create_milestone",
        description = "Add a milestone to a project."
    )]
    async fn create_milestone(
        &self,
        Parameters(p): Parameters<MilestoneParams>,
    ) -> Result<String, ErrorData> {
        let body = body_of(vec![
            ("project", Some(p.project)),
            ("name", Some(p.name)),
            ("description", p.description),
            ("target_date", p.target_date),
        ]);
        self.call(reqwest::Method::POST, "/api/v1/milestones", Some(body), &[])
            .await
    }

    #[tool(name = "create_label", description = "Create a workspace label.")]
    async fn create_label(
        &self,
        Parameters(p): Parameters<LabelParams>,
    ) -> Result<String, ErrorData> {
        let body = body_of(vec![("name", Some(p.name)), ("color", p.color)]);
        self.call(reqwest::Method::POST, "/api/v1/labels/new", Some(body), &[])
            .await
    }

    #[tool(
        name = "search_issues",
        description = "Search issues that are not archived by text (title, description, comments), state, team, assignee, delegate (an agent, \"me\" or \"none\"), project, label or cycle. Returns identifiers, titles, states, priorities and what each belongs to; use get_issue for a description."
    )]
    async fn search_issues(
        &self,
        Parameters(p): Parameters<SearchParams>,
    ) -> Result<String, ErrorData> {
        let mut q = vec![("brief", "true".to_string())];
        if let Some(v) = p.project {
            q.push(("project", v));
        }
        if let Some(v) = p.label {
            q.push(("label", v));
        }
        if let Some(v) = p.cycle {
            q.push(("cycle", v));
        }
        if let Some(v) = p.open {
            q.push(("open", v.to_string()));
        }
        if let Some(v) = p.query {
            q.push(("q", v));
        }
        if let Some(v) = p.state {
            q.push(("state", v));
        }
        if let Some(v) = p.team {
            q.push(("team", v));
        }
        if let Some(v) = p.assignee_id {
            q.push(("assignee", v));
        }
        if let Some(v) = p.delegate {
            q.push(("delegate", v));
        }
        if let Some(v) = p.limit {
            q.push(("limit", v.to_string()));
        }
        self.call(reqwest::Method::GET, "/api/v1/issues", None, &q)
            .await
    }

    #[tool(
        name = "get_description_history",
        description = "Read how an issue's description changed. Without version: its past versions, newest first, each one person's stretch of edits with who, when and how many lines were added and removed (at most 50 kept). With version (its number, \"latest\" or its id): that version's markdown text and a unified diff from the version before."
    )]
    async fn get_description_history(
        &self,
        Parameters(p): Parameters<HistoryParams>,
    ) -> Result<String, ErrorData> {
        let mut path = format!("/api/v1/issues/{}/description-versions", segment(&p.issue));
        if let Some(v) = p.version {
            path.push('/');
            path.push_str(&segment(&v));
        }
        self.call(reqwest::Method::GET, &path, None, &[]).await
    }

    #[tool(
        name = "project_changes",
        description = "What happened in a project since a time (default: the last 24 hours, at most 30 days): new and closed issues, status moves, assignments, comments, description edits, branches and pull requests, grouped by issue, with a summary and who did what. Use it to catch up instead of opening every issue. You see only what you may read."
    )]
    async fn project_changes(
        &self,
        Parameters(p): Parameters<ChangesParams>,
    ) -> Result<String, ErrorData> {
        let mut q = vec![];
        if let Some(since) = p.since {
            q.push(("since", since));
        }
        let path = format!("/api/v1/projects/{}/changes", segment(&p.project));
        self.call(reqwest::Method::GET, &path, None, &q).await
    }

    #[tool(
        name = "get_issue",
        description = "Get one issue with its description and comments (markdown), relations, files, code_links (the GitHub pull requests, GitLab merge requests, branches and commits linked to it, with their state) and branches (where people and agents work on it, with a chip: uncommitted, committed, pushed, pr_open, merged…)."
    )]
    async fn get_issue(&self, Parameters(p): Parameters<IssueRef>) -> Result<String, ErrorData> {
        self.call(
            reqwest::Method::GET,
            &format!("/api/v1/issues/{}", segment(&p.issue)),
            None,
            &[],
        )
        .await
    }

    #[tool(
        name = "create_issue",
        description = "Create an issue; the description is markdown and is the spec: what is wanted and why. It appears live in every connected client. The assignee is the person responsible; to work on it yourself, set delegate_agent_id to \"me\" and leave the assignee to a human."
    )]
    async fn create_issue(
        &self,
        Parameters(p): Parameters<CreateParams>,
    ) -> Result<String, ErrorData> {
        let mut body = json!({ "team": p.team, "title": p.title });
        for (k, v) in [
            ("description", p.description.map(Value::from)),
            ("priority", p.priority.map(Value::from)),
            ("state", p.state.map(Value::from)),
            ("assignee_id", opt_id(&p.assignee_id)),
            (
                "delegate_agent_id",
                self.delegate_id(&p.delegate_agent_id).await?,
            ),
            ("project", p.project.map(Value::from)),
            ("milestone", p.milestone.map(Value::from)),
            ("labels", p.labels.map(Value::from)),
            ("estimate", p.estimate.map(Value::from)),
            ("due_date", p.due_date.map(Value::from)),
            ("parent", p.parent.map(Value::from)),
            ("cycle", p.cycle.map(Value::from)),
        ] {
            if let Some(v) = v.filter(|v| !v.is_null()) {
                body[k] = v;
            }
        }
        self.call(reqwest::Method::POST, "/api/v1/issues", Some(body), &[])
            .await
    }

    #[tool(
        name = "update_issue",
        description = "Update fields of an issue: title, markdown description, priority, state, assignee, delegate, labels, project, milestone, cycle, estimate, due date or parent. Keep the description as the spec: put progress, findings and status in comments (comment), not in the description. Every edit of the description is kept in its history (get_description_history). To add or remove a few labels, use add_labels / remove_labels rather than resending labels. The assignee is the person responsible; to take an issue on, set delegate_agent_id to \"me\" and leave the assignee as it is."
    )]
    async fn update_issue(
        &self,
        Parameters(p): Parameters<UpdateParams>,
    ) -> Result<String, ErrorData> {
        let mut body = json!({});
        for (k, v) in [
            ("title", p.title.map(Value::from)),
            ("description", p.description.map(Value::from)),
            ("priority", p.priority.map(Value::from)),
            ("state", p.state.map(Value::from)),
            ("assignee_id", opt_id(&p.assignee_id)),
            (
                "delegate_agent_id",
                self.delegate_id(&p.delegate_agent_id).await?,
            ),
            ("label_ids", p.label_ids.map(Value::from)),
            ("labels", p.labels.map(Value::from)),
            ("add_labels", p.add_labels.map(Value::from)),
            ("remove_labels", p.remove_labels.map(Value::from)),
            ("project", p.project.map(Value::from)),
            ("milestone", p.milestone.map(Value::from)),
            ("cycle", p.cycle.map(Value::from)),
            ("estimate", p.estimate.as_ref().map(given)),
            ("due_date", p.due_date.map(Value::from)),
            ("parent", p.parent.map(Value::from)),
        ] {
            if let Some(v) = v {
                body[k] = v;
            }
        }
        self.call(
            reqwest::Method::PATCH,
            &format!("/api/v1/issues/{}", segment(&p.issue)),
            Some(body),
            &[],
        )
        .await
    }

    #[tool(
        name = "bulk_update_issues",
        description = "Make the same change to many issues in one call (at most 100): pick them by search filters, a saved view or a list of identifiers, and give the change (state, assignee, delegate, labels, add_labels/remove_labels, project, milestone, cycle, estimate, due date, parent; never title or description). First call it without confirm: nothing changes, and it answers how many issues match (`matched`), each one with the fields that would change, and those that would fail. Show that list to the user when it holds more than a few issues. Then call it again with the same arguments, confirm: true and expect: the matched count. Each issue is changed or fails on its own: the answer lists `updated`, `unchanged` and `failed` with the reason."
    )]
    async fn bulk_update_issues(
        &self,
        Parameters(p): Parameters<BulkParams>,
    ) -> Result<String, ErrorData> {
        if p.confirm && p.expect.is_none() {
            return Err(ErrorData::invalid_params(
                "confirm needs expect: the matched count of a call without confirm",
                None,
            ));
        }
        let b = p.patch;
        let mut patch = json!({});
        for (k, v) in [
            ("priority", b.priority.map(Value::from)),
            ("state", b.state.map(Value::from)),
            ("assignee_id", opt_id(&b.assignee_id)),
            (
                "delegate_agent_id",
                self.delegate_id(&b.delegate_agent_id).await?,
            ),
            ("labels", b.labels.map(Value::from)),
            ("add_labels", b.add_labels.map(Value::from)),
            ("remove_labels", b.remove_labels.map(Value::from)),
            ("project", b.project.map(Value::from)),
            ("milestone", b.milestone.map(Value::from)),
            ("cycle", b.cycle.map(Value::from)),
            ("estimate", b.estimate.as_ref().map(given)),
            ("due_date", b.due_date.map(Value::from)),
            ("parent", b.parent.map(Value::from)),
        ] {
            if let Some(v) = v {
                patch[k] = v;
            }
        }
        let mut body = json!({ "patch": patch, "dry_run": !p.confirm });
        if let Some(f) = &p.filter {
            body["filter"] = given(f);
        }
        if let Some(v) = p.view {
            body["view"] = json!(v);
        }
        if let Some(i) = p.issues {
            body["issues"] = json!(i);
        }
        if let Some(n) = p.expect {
            body["expect"] = json!(n);
        }
        let answer = self
            .call(
                reqwest::Method::POST,
                "/api/v1/issues/bulk",
                Some(body),
                &[],
            )
            .await?;
        if p.confirm {
            return Ok(answer);
        }
        let matched = serde_json::from_str::<Value>(&answer)
            .ok()
            .and_then(|j| j["matched"].as_u64())
            .unwrap_or(0);
        Ok(format!(
            "{answer}\n\nNothing was changed (dry run). To apply, call bulk_update_issues again with the same arguments, confirm: true and expect: {matched}."
        ))
    }

    #[tool(
        name = "comment",
        description = "Add a markdown comment to an issue. The comment is attributed to this agent."
    )]
    async fn comment(&self, Parameters(p): Parameters<CommentParams>) -> Result<String, ErrorData> {
        self.call(
            reqwest::Method::POST,
            &format!("/api/v1/issues/{}/comments", segment(&p.issue)),
            Some(json!({ "body": p.body })),
            &[],
        )
        .await
    }

    #[tool(
        name = "list_my_delegated_issues",
        description = "List the open issues delegated to this agent."
    )]
    async fn list_my_delegated_issues(&self) -> Result<String, ErrorData> {
        self.call(reqwest::Method::GET, "/api/v1/me/delegated", None, &[])
            .await
    }

    #[tool(
        name = "move_state",
        description = "Move an issue to another workflow state by name, e.g. \"In Progress\" or \"Done\"."
    )]
    async fn move_state(&self, Parameters(p): Parameters<MoveParams>) -> Result<String, ErrorData> {
        self.call(
            reqwest::Method::POST,
            &format!("/api/v1/issues/{}/state", segment(&p.issue)),
            Some(json!({ "state": p.state })),
            &[],
        )
        .await
    }

    #[tool(
        name = "set_issue_branch",
        description = "Say which git branch you work on for an issue, and how far it has got: call it when you create the branch or worktree (status \"uncommitted\"), after committing (\"committed\") and after pushing (\"pushed\"), and with clear=true when the worktree is removed. Each person or agent has one branch per issue. The issue then shows the branch with a chip that turns to \"PR open\", \"Merged\" or \"Closed\" by itself once a pull request of that branch is linked. Never send a local path: it is refused."
    )]
    async fn set_issue_branch(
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
        name = "set_issue_subscription",
        description = "Follow an issue (subscribed=true) to hear of its comments and status changes, or stop (subscribed=false), even for an issue you created or are assigned. clear=true drops your choice: you then hear of the issues you created or are assigned. Commenting alone does not subscribe you. Assignments and @mentions always reach you. Answers {subscribed, explicit}."
    )]
    async fn set_issue_subscription(
        &self,
        Parameters(p): Parameters<SubscriptionParams>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/v1/issues/{}/subscription", segment(&p.issue));
        if p.clear {
            return self.call(reqwest::Method::DELETE, &path, None, &[]).await;
        }
        let Some(subscribed) = p.subscribed else {
            return Err(ErrorData::invalid_params(
                "say subscribed=true or false, or clear=true",
                None,
            ));
        };
        let body = json!({ "subscribed": subscribed });
        self.call(reqwest::Method::PUT, &path, Some(body), &[])
            .await
    }
}
