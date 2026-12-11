//! Public JSON API (used by agents and the MCP server). Every write goes through the same
//! mutation pipeline as the desktop client, so permissions, history and notifications apply.
use crate::api_doc::ErrorBody;
use crate::api_issue_fields::{Narrow, Planning, brief, present};
use crate::api_planning::format_day;
use crate::api_projects::{milestone_op, resolve_labels, resolve_project};
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use model::*;
use protocol::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sync_server::Store;
use sync_server::transaction as mk_tx;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/teams", get(teams))
        .route("/api/v1/labels", get(labels))
        .route("/api/v1/statuses", get(statuses))
        .route("/api/v1/members", get(members))
        .route("/api/v1/issues", get(search_issues).post(create_issue))
        .route("/api/v1/issues/{id}", get(get_issue).patch(update_issue))
        .route("/api/v1/issues/{id}/comments", post(add_comment))
        .route("/api/v1/issues/{id}/state", post(move_state))
        .route("/api/v1/me", get(me))
        .route("/api/v1/me/delegated", get(delegated))
        .merge(crate::attachments::routes())
        .merge(crate::link_previews::routes())
}

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Ws {
    /// The workspace; a token kept to one workspace may leave it out.
    pub workspace: Option<Uuid>,
}

pub(crate) fn resolve_ws(a: &Authed, q: &Ws) -> ApiResult<Uuid> {
    q.workspace
        .or(a.workspace_lock)
        .ok_or_else(|| ApiError::bad("`workspace` is required"))
}

pub(crate) struct View {
    rows: Vec<Row>,
}
impl View {
    pub(crate) fn of(&self, m: ModelKind) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.model == m)
    }
    pub(crate) fn get(&self, m: ModelKind, id: Uuid) -> Option<&Row> {
        self.of(m).find(|r| r.id == id)
    }
}

pub(crate) async fn view(st: &AppState, ctx: &sync_server::AuthCtx) -> ApiResult<View> {
    if !ctx.system && !ctx.scopes.has(sync_server::Scope::Read) {
        return Err(ApiError::forbidden("token lacks read scope"));
    }
    let p = st.engine.principal(ctx).await?;
    let (_, rows) = st.store.snapshot(ctx.workspace_id, &p.groups).await?;
    Ok(View { rows })
}

pub(crate) fn identifier(v: &View, r: &Row) -> String {
    let team = r
        .id_field("team_id")
        .and_then(|t| v.get(ModelKind::Team, t));
    format!("{}-{}", team.map_or("?", |t| t.str("key")), r.int("number"))
}

/// The pull and merge requests, branches and commits linked to `issue`, oldest first: GitHub's
/// (`GitLink`) and GitLab's (`ExternalLink`). Other products' links (Sentry's issues) are not code.
pub(crate) fn code_links_json(v: &View, issue: Uuid) -> Vec<J> {
    let mut rows: Vec<&Row> = v
        .of(ModelKind::GitLink)
        .chain(
            v.of(ModelKind::ExternalLink)
                .filter(|l| (GIT_PULL_REQUEST..=GIT_COMMIT).contains(&l.int("kind"))),
        )
        .filter(|l| l.id_field("issue_id") == Some(issue))
        .collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    rows.into_iter()
        .map(|l| {
            let forge = match l.model {
                ModelKind::GitLink => "github",
                _ => l.str("provider"),
            };
            let kind = match l.int("kind") {
                GIT_BRANCH => "branch",
                GIT_COMMIT => "commit",
                _ => "pull_request",
            };
            let state = match l.int("state") {
                GIT_DRAFT => "draft",
                GIT_MERGED => "merged",
                GIT_CLOSED => "closed",
                _ => "open",
            };
            json!({
                "forge": forge,
                "kind": kind,
                "repository": l.str("repo"),
                "number": l.int("number"),
                "reference": l.str("reference"),
                "title": l.str("title"),
                "state": state,
                "url": l.str("url"),
            })
        })
        .collect()
}

pub(crate) fn issue_json(v: &View, r: &Row) -> J {
    let state = r
        .id_field("state_id")
        .and_then(|s| v.get(ModelKind::WorkflowState, s));
    let desc = match r.get("description") {
        Some(Value::Bytes(b)) => markdown::markdown_of(b),
        _ => String::new(),
    };
    let name_of = |m: ModelKind, id: Option<Uuid>| {
        id.and_then(|id| v.get(m, id))
            .map(|x| x.str("name").to_string())
    };
    let labels: Vec<String> = r
        .ids("label_ids")
        .iter()
        .filter_map(|l| name_of(ModelKind::Label, Some(*l)))
        .collect();
    let milestone = v
        .get(ModelKind::IssueMilestone, issue_milestone_id(r.id))
        .and_then(|l| l.id_field("milestone_id"));
    let cycle = r
        .id_field("cycle_id")
        .and_then(|c| v.get(ModelKind::Cycle, c))
        .map(|c| json!({"number": c.int("number"), "name": c.str("name")}));
    let int = |field: &str| r.get(field).and_then(Value::as_int);
    json!({
        "cycle": cycle,
        "estimate": int("estimate"),
        "due_date": int("due_date").map(format_day),
        "delegate": name_of(ModelKind::User, r.id_field("delegate_agent_id")),
        "labels": labels,
        "project": name_of(ModelKind::Project, r.id_field("project_id")),
        "milestone": name_of(ModelKind::Milestone, milestone),
        "assignee": name_of(ModelKind::User, r.id_field("assignee_id")),
        "parent": r.id_field("parent_id").and_then(|p| v.get(ModelKind::Issue, p)).map(|p| identifier(v, p)),
        "id": r.id,
        "identifier": identifier(v, r),
        "team_id": r.id_field("team_id"),
        "title": r.str("title"),
        "description": desc,
        "state": state.map(|s| json!({"id": s.id, "name": s.str("name"), "kind": s.int("kind")})),
        "priority": r.int("priority"),
        "assignee_id": r.id_field("assignee_id"),
        "delegate_agent_id": r.id_field("delegate_agent_id"),
        "label_ids": r.ids("label_ids"),
        "project_id": r.id_field("project_id"),
        "cycle_id": r.id_field("cycle_id"),
        "archived": !matches!(r.get("archived_at"), Some(Value::Null) | None),
        "created_at": r.int("created_at"),
    })
}

#[utoipa::path(
    get, path = "/api/v1/teams", operation_id = "listTeams", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`teams`, each with its workflow `states`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn teams(State(st): State<AppState>, a: Authed, Query(q): Query<Ws>) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let out: Vec<J> = v
        .of(ModelKind::Team)
        .map(|t| {
            let states: Vec<J> = v.of(ModelKind::WorkflowState).filter(|s| s.id_field("team_id") == Some(t.id)).map(|s| json!({"id": s.id, "name": s.str("name"), "kind": s.int("kind"), "position": s.str("position")})).collect();
            json!({"id": t.id, "key": t.str("key"), "name": t.str("name"), "states": states})
        })
        .collect();
    Ok(Json(json!({ "teams": out })))
}

/// The workflow statuses by name, each once however many teams have it: a name means that status
/// in every team, so a form can offer one list whatever the team.
#[utoipa::path(
    get, path = "/api/v1/statuses", operation_id = "listStatuses", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`statuses`: each name once, with its `kind` and the `teams` (keys) that have it, in the order of the first team that has it.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn statuses(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let mut teams: Vec<&Row> = v.of(ModelKind::Team).collect();
    teams.sort_by_key(|t| (t.str("key").to_string(), t.id));
    let mut out: Vec<(String, J)> = vec![];
    for team in teams {
        let mut states: Vec<&Row> = v
            .of(ModelKind::WorkflowState)
            .filter(|s| s.id_field("team_id") == Some(team.id))
            .collect();
        states.sort_by_key(|s| (s.str("position").to_string(), s.id));
        for s in states {
            let name = s.str("name").to_string();
            let key = name.to_lowercase();
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some((_, j)) => j["teams"]
                    .as_array_mut()
                    .expect("built as an array")
                    .push(json!(team.str("key"))),
                None => out.push((
                    key,
                    json!({"name": name, "kind": s.int("kind"), "teams": [team.str("key")]}),
                )),
            }
        }
    }
    let statuses: Vec<J> = out.into_iter().map(|(_, j)| j).collect();
    Ok(Json(json!({ "statuses": statuses })))
}

#[utoipa::path(
    get, path = "/api/v1/labels", operation_id = "listLabels", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`labels`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn labels(State(st): State<AppState>, a: Authed, Query(q): Query<Ws>) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let out: Vec<J> = v.of(ModelKind::Label).map(|l| json!({"id": l.id, "name": l.str("name"), "color": l.str("color"), "team_id": l.id_field("team_id")})).collect();
    Ok(Json(json!({ "labels": out })))
}

/// The workspace's members (people and agents) the caller can see: to choose an assignee.
#[utoipa::path(
    get, path = "/api/v1/members", operation_id = "listMembers", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`members`, people and agents, by name, each with an `avatar` (`character`, `face`, `color`): their chosen companion, else the default of their id (an agent is a robot).", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn members(State(st): State<AppState>, a: Authed, Query(q): Query<Ws>) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let mut out: Vec<J> = v
        .of(ModelKind::User)
        .map(|u| {
            json!({
                "id": u.id, "name": u.str("name"), "email": u.str("email"),
                "is_agent": u.int("kind") == USER_AGENT,
                "avatar": avatar_json(&v, u),
            })
        })
        .collect();
    out.sort_by(|x, y| x["name"].as_str().cmp(&y["name"].as_str()));
    Ok(Json(json!({ "members": out })))
}

/// How a person is drawn: their chosen character and face, else the defaults of their id.
fn avatar_json(v: &View, u: &Row) -> J {
    let (character, face) = match v.get(ModelKind::UserAvatar, user_avatar_id(u.id)) {
        Some(r) => (r.str("character"), r.str("face")),
        None => default_avatar(u.id, u.int("kind") == USER_AGENT),
    };
    json!({"character": character, "face": face, "color": u.str("color")})
}

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    pub workspace: Option<Uuid>,
    pub q: Option<String>,
    /// Only issues with exactly this title (ignoring case and surrounding spaces).
    pub title: Option<String>,
    pub state: Option<String>,
    pub assignee: Option<Uuid>,
    /// Only issues delegated to this agent: its id or name, "me" (the caller), or "none" for
    /// issues delegated to no agent.
    pub delegate: Option<String>,
    pub team: Option<String>,
    pub limit: Option<usize>,
    pub project: Option<String>,
    pub label: Option<String>,
    pub cycle: Option<String>,
    /// Leave out done and canceled issues.
    pub open: Option<bool>,
    /// Without descriptions and ids.
    pub brief: Option<bool>,
}

/// Whether the title, the description or a comment of `issue` contains `needle` (lower case).
fn mentions(v: &View, issue: &Row, needle: &str) -> bool {
    let says = |r: &Row, field: &str| match r.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b).to_lowercase().contains(needle),
        _ => false,
    };
    issue.str("title").to_lowercase().contains(needle)
        || says(issue, "description")
        || v.of(ModelKind::Comment)
            .any(|c| c.id_field("issue_id") == Some(issue.id) && says(c, "body"))
}

#[utoipa::path(
    get, path = "/api/v1/issues", operation_id = "searchIssues", tag = "issues",
    params(SearchQuery),
    responses((status = 200, description = "`issues` (newest first, at most `limit`) and `total`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn search_issues(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<J>> {
    let ctx = st
        .ctx_for(
            &a,
            resolve_ws(
                &a,
                &Ws {
                    workspace: q.workspace,
                },
            )?,
        )
        .await?;
    let v = view(&st, &ctx).await?;
    let filter = IssueFilter {
        q: q.q,
        title: q.title,
        state: q.state,
        assignee: q.assignee,
        delegate: q.delegate,
        team: q.team,
        project: q.project,
        label: q.label,
        cycle: q.cycle,
        open: q.open.unwrap_or(false),
    };
    let hits = matching(&v, ctx.user_id, now_ms(&st), filter)?;
    let limit = q.limit.unwrap_or(50).min(200);
    let short = q.brief.unwrap_or(false);
    let issues: Vec<J> = hits
        .iter()
        .take(limit)
        .map(|r| issue_json(&v, r))
        .map(|j| if short { brief(j) } else { j })
        .collect();
    Ok(Json(json!({ "issues": issues, "total": hits.len() })))
}

/// What issues are searched by: the filters of `searchIssues`, shared with the bulk update so the
/// two always agree on what matches.
#[derive(Default)]
pub(crate) struct IssueFilter {
    pub q: Option<String>,
    pub title: Option<String>,
    pub state: Option<String>,
    pub assignee: Option<Uuid>,
    pub delegate: Option<String>,
    pub team: Option<String>,
    pub project: Option<String>,
    pub label: Option<String>,
    pub cycle: Option<String>,
    pub open: bool,
}

/// The live issues `f` admits, newest first. `me` is who "me" is.
pub(crate) fn matching(v: &View, me: Uuid, now_ms: i64, f: IssueFilter) -> ApiResult<Vec<&Row>> {
    let needle = f.q.as_deref().map(str::to_lowercase);
    let narrow = Narrow {
        project: f.project,
        label: f.label,
        cycle: f.cycle,
        open: f.open,
    };
    let narrowed = narrow.matcher(v, now_ms)?;
    let team = f.team.as_deref().and_then(|t| resolve_team(v, t));
    let delegate = match f.delegate.as_deref() {
        Some(d) => Some(resolve_delegate(v, d, me)?),
        None => None,
    };
    let mut hits: Vec<&Row> = v
        .of(ModelKind::Issue)
        .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
        .filter(|r| team.is_none_or(|t| r.id_field("team_id") == Some(t)))
        .filter(|r| {
            f.assignee
                .is_none_or(|u| r.id_field("assignee_id") == Some(u))
        })
        .filter(|r| {
            delegate
                .as_ref()
                .is_none_or(|d| d.contains(&r.id_field("delegate_agent_id")))
        })
        .filter(|r| {
            f.state.as_deref().is_none_or(|s| {
                r.id_field("state_id")
                    .and_then(|id| v.get(ModelKind::WorkflowState, id))
                    .is_some_and(|st| st.str("name").eq_ignore_ascii_case(s))
            })
        })
        .filter(|r| narrowed(r))
        .filter(|r| {
            f.title
                .as_deref()
                .is_none_or(|t| r.str("title").trim().eq_ignore_ascii_case(t.trim()))
        })
        .filter(|r| needle.as_deref().is_none_or(|n| mentions(v, r, n)))
        .collect();
    hits.sort_by(|a, b| {
        b.int("created_at")
            .cmp(&a.int("created_at"))
            .then(b.int("number").cmp(&a.int("number")))
    });
    Ok(hits)
}

/// The delegates a `delegate` filter accepts: `None` for "none", the caller for "me", else the
/// agent of that id, or every agent of that name (ignoring case). Not an agent: refused.
fn resolve_delegate(v: &View, d: &str, me: Uuid) -> ApiResult<Vec<Option<Uuid>>> {
    let d = d.trim();
    if d.eq_ignore_ascii_case("none") {
        return Ok(vec![None]);
    }
    if d.eq_ignore_ascii_case("me") {
        return Ok(vec![Some(me)]);
    }
    let agents = v
        .of(ModelKind::User)
        .filter(|u| u.int("kind") == USER_AGENT);
    let found: Vec<Option<Uuid>> = match Uuid::parse_str(d) {
        Ok(id) => agents.filter(|u| u.id == id).map(|u| Some(u.id)).collect(),
        Err(_) => agents
            .filter(|u| u.str("name").trim().eq_ignore_ascii_case(d))
            .map(|u| Some(u.id))
            .collect(),
    };
    if found.is_empty() {
        return Err(ApiError::bad(format!(
            "no agent \"{d}\": give an agent's id or name, \"me\" or \"none\" (list_members)"
        )));
    }
    Ok(found)
}

pub(crate) fn resolve_team(v: &View, t: &str) -> Option<Uuid> {
    if let Ok(id) = Uuid::parse_str(t) {
        return v.get(ModelKind::Team, id).map(|r| r.id);
    }
    v.of(ModelKind::Team)
        .find(|r| r.str("key").eq_ignore_ascii_case(t))
        .map(|r| r.id)
}

pub(crate) fn resolve_issue(v: &View, id_or_key: &str) -> Option<Row> {
    if let Ok(id) = Uuid::parse_str(id_or_key) {
        return v.get(ModelKind::Issue, id).cloned();
    }
    let (key, num) = id_or_key.rsplit_once('-')?;
    let num: i64 = num.parse().ok()?;
    let team = resolve_team(v, key)?;
    v.of(ModelKind::Issue)
        .find(|r| r.id_field("team_id") == Some(team) && r.int("number") == num)
        .cloned()
}

fn resolve_state(v: &View, team: Uuid, s: &str) -> Option<Uuid> {
    if let Ok(id) = Uuid::parse_str(s) {
        return v.get(ModelKind::WorkflowState, id).map(|r| r.id);
    }
    v.of(ModelKind::WorkflowState)
        .find(|r| r.id_field("team_id") == Some(team) && r.str("name").eq_ignore_ascii_case(s))
        .map(|r| r.id)
}

#[utoipa::path(
    get, path = "/api/v1/issues/{id}", operation_id = "getIssue", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), Ws),
    responses((status = 200, description = "The issue with its comments, relations, attachments, sub-issues, `code_links`: the pull requests (GitHub) and merge requests (GitLab), branches and commits linked to it, each `{forge: github|gitlab, kind: pull_request|branch|commit, repository, number, reference, title, state: open|draft|merged|closed, url}`, `branches`: where people and agents work on it, as `setIssueBranch` answers them, `description_versions`: how many past versions of the description `listDescriptionVersions` has, and `subscribed`: whether you follow the issue (`setIssueSubscription`).", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody))
)]
async fn get_issue(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let r = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let comments: Vec<J> = v
        .of(ModelKind::Comment)
        .filter(|c| c.id_field("issue_id") == Some(r.id))
        .map(|c| json!({"id": c.id, "author_id": c.id_field("author_id"), "author": c.id_field("author_id").and_then(|u| v.get(ModelKind::User, u)).map(|u| u.str("name").to_string()), "body": match c.get("body") { Some(Value::Bytes(b)) => markdown::markdown_of(b), _ => String::new() }, "created_at": c.int("created_at")}))
        .collect();
    let mut j = issue_json(&v, &r);
    j["comments"] = json!(comments);
    j["relations"] = crate::api_agent::relations_json(&v, r.id);
    j["attachments"] = crate::api_agent::attachments_json(&v, r.id);
    j["deleted"] = json!(v.get(ModelKind::IssueTrash, issue_trash_id(r.id)).is_some());
    j["code_links"] = json!(code_links_json(&v, r.id));
    j["branches"] = json!(crate::api_branch::branches_json(&v, r.id));
    j["subscribed"] =
        crate::api_subscription::subscription_json(&v, &r, ctx.user_id)["subscribed"].clone();
    j["description_versions"] = json!(
        v.of(ModelKind::IssueDescriptionVersion)
            .filter(|d| d.id_field("issue_id") == Some(r.id))
            .count()
    );
    j["sub_issues"] = v
        .of(ModelKind::Issue)
        .filter(|s| s.id_field("parent_id") == Some(r.id))
        .map(|s| issue_json(&v, s))
        .collect();
    Ok(Json(j))
}

pub(crate) async fn run(st: &AppState, ctx: &sync_server::AuthCtx, ops: Vec<Op>) -> ApiResult<i64> {
    let tx = mk_tx(ops);
    let tx_id = tx.tx_id;
    if let Some(token) = ctx.token {
        crate::change_origins::record(st, ctx.workspace_id, tx_id, token).await?;
    }
    match st.engine.mutate(ctx, tx).await? {
        ServerMsg::Ack { sync_id, .. } => {
            if ctx.token.is_some() {
                crate::change_origins::settle(st, ctx.workspace_id, tx_id, sync_id).await?;
            }
            Ok(sync_id)
        }
        ServerMsg::Nack { error, .. } => Err(ApiError(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            error,
        )),
        _ => Err(ApiError::internal("unexpected reply")),
    }
}

fn now_ms(st: &AppState) -> i64 {
    st.engine.clock.now_ms()
}

#[derive(Deserialize, ToSchema)]
pub struct NewIssue {
    pub workspace: Option<Uuid>,
    pub team: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<i64>,
    pub state: Option<String>,
    pub assignee_id: Option<Uuid>,
    pub delegate_agent_id: Option<Uuid>,
    #[serde(default)]
    pub label_ids: Vec<Uuid>,
    /// Label names or ids, added to `label_ids`.
    #[serde(default)]
    pub labels: Vec<String>,
    /// Project name or id.
    pub project: Option<String>,
    /// Milestone name or id inside that project.
    pub milestone: Option<String>,
    #[serde(flatten)]
    planning: Planning,
}

#[utoipa::path(
    post, path = "/api/v1/issues", operation_id = "createIssue", tag = "issues",
    request_body = NewIssue,
    responses((status = 200, description = "The new issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create_issue(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewIssue>,
) -> ApiResult<Json<J>> {
    let ctx = st
        .ctx_for(
            &a,
            resolve_ws(
                &a,
                &Ws {
                    workspace: b.workspace,
                },
            )?,
        )
        .await?;
    let v = view(&st, &ctx).await?;
    let id = create_in(&st, &ctx, &v, b, ctx.user_id).await?;
    let v = view(&st, &ctx).await?;
    let r = v
        .get(ModelKind::Issue, id)
        .ok_or_else(|| ApiError::internal("created issue not visible"))?;
    Ok(Json(issue_json(&v, r)))
}

/// Everything `ctx` may read in its workspace; for a system context (a connector's actor, which
/// is no member), every team's.
pub(crate) async fn view_as(st: &AppState, ctx: &sync_server::AuthCtx) -> ApiResult<View> {
    if !ctx.system {
        return view(st, ctx).await;
    }
    let mut groups: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'")
            .bind(ctx.workspace_id)
            .fetch_all(&st.pg)
            .await?;
    groups.push(ctx.workspace_id);
    let (_, rows) = st.store.snapshot(ctx.workspace_id, &groups).await?;
    Ok(View { rows })
}

/// Create the issue `b` describes as `ctx`, seeing `v`, made by `creator`; answers its id.
pub(crate) async fn create_in(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    v: &View,
    b: NewIssue,
    creator: Uuid,
) -> ApiResult<Uuid> {
    let team = resolve_team(v, &b.team).ok_or_else(|| ApiError::not_found("team not found"))?;
    let state = match &b.state {
        Some(s) => resolve_state(v, team, s).ok_or_else(|| ApiError::bad("unknown state"))?,
        None => v
            .of(ModelKind::WorkflowState)
            .filter(|s| s.id_field("team_id") == Some(team) && s.int("kind") == STATE_TODO)
            .map(|s| s.id)
            .next()
            .or_else(|| {
                v.of(ModelKind::WorkflowState)
                    .find(|s| s.id_field("team_id") == Some(team))
                    .map(|s| s.id)
            })
            .ok_or_else(|| ApiError::bad("team has no workflow states"))?,
    };
    let last_key = v
        .of(ModelKind::Issue)
        .filter(|r| r.id_field("team_id") == Some(team))
        .map(|r| r.str("sort_key").to_string())
        .max();
    let mut label_ids = b.label_ids;
    label_ids.extend(resolve_labels(v, team, &b.labels)?);
    let project_id = match &b.project {
        Some(p) => Some(resolve_project(v, p)?),
        None => None,
    };
    let id = Uuid::now_v7();
    let milestone = match &b.milestone {
        Some(m) => Some(milestone_op(v, id, team, project_id, m)?),
        None => None,
    };
    let planned = b.planning.fields(v, id, team, now_ms(st))?;
    let issue = Issue {
        id,
        team_id: team,
        number: 0,
        title: b.title.clone(),
        description: LoroBytes(
            b.description
                .as_deref()
                .map(markdown::from_markdown)
                .unwrap_or_default(),
        ),
        state_id: state,
        priority: b.priority.unwrap_or(0),
        assignee_id: b.assignee_id,
        delegate_agent_id: b.delegate_agent_id,
        label_ids,
        estimate: None,
        due_date: None,
        parent_id: None,
        project_id,
        cycle_id: None,
        sort_key: fracindex::between(last_key.as_deref(), None),
        creator_id: creator,
        created_at: now_ms(st),
        archived_at: None,
    };
    let mut fields = issue.to_fields();
    fields.extend(planned);
    let mut ops = vec![Op::Insert {
        model: ModelKind::Issue,
        id,
        fields,
    }];
    ops.extend(milestone);
    run(st, ctx, ops).await?;
    Ok(id)
}

#[derive(Deserialize, Default, ToSchema)]
#[schema(as = IssuePatch)]
pub struct Patch {
    pub workspace: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<i64>,
    pub state: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub assignee_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "present")]
    pub delegate_agent_id: Option<Option<Uuid>>,
    pub label_ids: Option<Vec<Uuid>>,
    /// Replace the labels, by name or id.
    pub labels: Option<Vec<String>>,
    /// Add these labels (by name or id) to the issue's current ones, merged on the server: a
    /// label someone else adds meanwhile is kept. After `labels` or `label_ids` when given.
    pub add_labels: Option<Vec<String>>,
    /// Take these labels (by name or id) off the issue, merged on the server like `add_labels`.
    pub remove_labels: Option<Vec<String>>,
    /// Project name or id, or "none".
    pub project: Option<String>,
    /// Milestone name or id inside the project, or "none".
    pub milestone: Option<String>,
    #[serde(flatten)]
    planning: Planning,
}

#[utoipa::path(
    patch, path = "/api/v1/issues/{id}", operation_id = "updateIssue", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = Patch,
    responses((status = 200, description = "The changed issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn update_issue(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<Patch>,
) -> ApiResult<Json<J>> {
    let ctx = st
        .ctx_for(
            &a,
            resolve_ws(
                &a,
                &Ws {
                    workspace: b.workspace,
                },
            )?,
        )
        .await?;
    let v = view(&st, &ctx).await?;
    let r = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let Change {
        mut fields,
        labels,
        ops: more,
    } = change_of(&v, &r, &b, now_ms(&st))?;
    // Held until the write is done, so that two merges of the same issue's labels do not both
    // start from the same list.
    let held = match labels {
        Some(edit) => Some(edit.apply(&st, &ctx, r.id, &mut fields).await?),
        None => None,
    };
    let mut ops = vec![];
    if !fields.is_empty() {
        ops.push(Op::Update {
            model: ModelKind::Issue,
            id: r.id,
            fields,
        });
    }
    ops.extend(more);
    if !ops.is_empty() {
        run(&st, &ctx, ops).await?;
    }
    if let Some(held) = held {
        held.release().await?;
    }
    let v = view(&st, &ctx).await?;
    Ok(Json(issue_json(
        &v,
        v.get(ModelKind::Issue, r.id)
            .ok_or_else(|| ApiError::not_found("issue not found"))?,
    )))
}

/// What a `Patch` writes on one issue, with names resolved in the issue's own team.
pub(crate) struct Change {
    /// The issue's own fields, `label_ids` not yet merged with `labels`.
    pub fields: Fields,
    /// Labels to add and take off, merged when written.
    pub labels: Option<crate::api_labels::LabelEdit>,
    /// The other writes: the description, the milestone.
    pub ops: Vec<Op>,
}

/// What `b` writes on issue `r`. Shared by `updateIssue` and the bulk update.
pub(crate) fn change_of(v: &View, r: &Row, b: &Patch, now_ms: i64) -> ApiResult<Change> {
    let mut f = Fields::new();
    if let Some(t) = &b.title {
        f.insert("title".into(), Value::Str(t.clone()));
    }
    if let Some(p) = b.priority {
        f.insert("priority".into(), Value::Int(p));
    }
    let team = r.id_field("team_id").unwrap_or_default();
    if let Some(s) = &b.state {
        f.insert(
            "state_id".into(),
            Value::Id(resolve_state(v, team, s).ok_or_else(|| ApiError::bad("unknown state"))?),
        );
    }
    if let Some(x) = b.assignee_id {
        f.insert("assignee_id".into(), x.map_or(Value::Null, Value::Id));
    }
    if let Some(x) = b.delegate_agent_id {
        f.insert("delegate_agent_id".into(), x.map_or(Value::Null, Value::Id));
    }
    if let Some(l) = &b.label_ids {
        f.insert("label_ids".into(), Value::Ids(l.clone()));
    }
    if let Some(l) = &b.labels {
        f.insert("label_ids".into(), Value::Ids(resolve_labels(v, team, l)?));
    }
    let labels = crate::api_labels::LabelEdit::new(
        v,
        team,
        b.add_labels.as_deref(),
        b.remove_labels.as_deref(),
    )?;
    let mut project = r.id_field("project_id");
    if let Some(p) = &b.project {
        project = if p.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(resolve_project(v, p)?)
        };
        f.insert("project_id".into(), project.map_or(Value::Null, Value::Id));
    }
    f.extend(b.planning.fields(v, r.id, team, now_ms)?);
    // A milestone belongs to a project, so it does not follow an issue into another one.
    let left = project != r.id_field("project_id")
        && v.get(ModelKind::IssueMilestone, issue_milestone_id(r.id))
            .is_some_and(|m| m.id_field("milestone_id").is_some());
    let milestone = match b.milestone.as_deref().or(left.then_some("none")) {
        Some(m) => Some(milestone_op(v, r.id, team, project, m)?),
        None => None,
    };
    let mut ops = vec![];
    if let Some(d) = &b.description {
        let cur = match r.get("description") {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        };
        // What was read and sent back unchanged is not an edit.
        if markdown::to_markdown(&richtext::layout_of(&cur)) != *d {
            ops.push(Op::LoroUpdate {
                model: ModelKind::Issue,
                id: r.id,
                field: "description".into(),
                update: markdown::replace_markdown(&cur, d),
            });
        }
    }
    ops.extend(milestone);
    Ok(Change {
        fields: f,
        labels,
        ops,
    })
}

impl Patch {
    /// Whether it asks for no change at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.priority.is_none()
            && self.state.is_none()
            && self.assignee_id.is_none()
            && self.delegate_agent_id.is_none()
            && self.label_ids.is_none()
            && self.labels.is_none()
            && self.add_labels.is_none()
            && self.remove_labels.is_none()
            && self.project.is_none()
            && self.milestone.is_none()
            && self.planning.is_empty()
    }
}

#[derive(Deserialize, ToSchema)]
pub struct StateBody {
    pub workspace: Option<Uuid>,
    pub state: String,
}

#[utoipa::path(
    post, path = "/api/v1/issues/{id}/state", operation_id = "moveIssueState", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = StateBody,
    responses((status = 200, description = "The changed issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn move_state(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<StateBody>,
) -> ApiResult<Json<J>> {
    update_issue(
        State(st),
        a,
        Path(id),
        Json(Patch {
            workspace: b.workspace,
            state: Some(b.state),
            ..Patch::default()
        }),
    )
    .await
}

#[derive(Deserialize, ToSchema)]
pub struct CommentBody {
    pub workspace: Option<Uuid>,
    pub body: String,
}

#[utoipa::path(
    post, path = "/api/v1/issues/{id}/comments", operation_id = "addComment", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = CommentBody,
    responses((status = 200, description = "The new comment's `id`.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn add_comment(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<CommentBody>,
) -> ApiResult<Json<J>> {
    let ctx = st
        .ctx_for(
            &a,
            resolve_ws(
                &a,
                &Ws {
                    workspace: b.workspace,
                },
            )?,
        )
        .await?;
    let v = view(&st, &ctx).await?;
    let r = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let cid = comment_in(&st, &ctx, &r, &b.body).await?;
    Ok(Json(json!({ "id": cid })))
}

/// Comment `body` (Markdown) on `issue` as `ctx`'s person; the engine checks they may.
pub(crate) async fn comment_in(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    issue: &Row,
    body: &str,
) -> ApiResult<Uuid> {
    if body.trim().is_empty() || body.len() > 64_000 {
        return Err(ApiError::bad("comment must be 1..64000 bytes"));
    }
    let cid = Uuid::now_v7();
    let c = Comment {
        id: cid,
        team_id: issue.id_field("team_id").unwrap_or_default(),
        issue_id: issue.id,
        author_id: ctx.user_id,
        body: LoroBytes(markdown::from_markdown(body)),
        parent_id: None,
        created_at: now_ms(st),
    };
    run(
        st,
        ctx,
        vec![Op::Insert {
            model: ModelKind::Comment,
            id: cid,
            fields: c.to_fields(),
        }],
    )
    .await?;
    Ok(cid)
}

/// Who the token acts as and where: what a connection shows ("Ada in Acme") and tests with.
#[utoipa::path(
    get, path = "/api/v1/me", operation_id = "whoAmI", tag = "workspace",
    responses((status = 200, description = "The `user`, the `workspaces` the token may use (one when it is kept to one), its `scopes` and `kind` (`oauth`, `personal` or `agent`).", body = Object))
)]
async fn me(State(st): State<AppState>, a: Authed) -> ApiResult<Json<J>> {
    let user = sqlx::query!(
        "SELECT id, name, email FROM accounts WHERE id = $1",
        a.account_id
    )
    .fetch_one(&st.pg)
    .await?;
    let workspaces = sqlx::query!(
        r#"SELECT w.workspace_id AS "id!", w.slug AS "slug!", w.name AS "name!"
           FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id
           WHERE m.account_id = $1 AND w.deleting_at IS NULL AND ($2::uuid IS NULL OR w.workspace_id = $2)
           ORDER BY w.name"#,
        a.account_id,
        a.workspace_lock
    )
    .fetch_all(&st.pg)
    .await?;
    let workspaces: Vec<J> = workspaces
        .iter()
        .map(|w| json!({"id": w.id, "slug": w.slug, "name": w.name}))
        .collect();
    Ok(Json(json!({
        "user": {"id": user.id, "name": user.name, "email": user.email},
        "workspaces": workspaces,
        "scopes": a.scopes.to_text().split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>(),
        "kind": a.kind,
    })))
}

#[utoipa::path(
    get, path = "/api/v1/me/delegated", operation_id = "listDelegatedIssues", tag = "issues",
    params(Ws),
    responses((status = 200, description = "`issues` delegated to the caller and not done or canceled.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn delegated(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let mine: Vec<J> = v
        .of(ModelKind::Issue)
        .filter(|r| {
            r.id_field("delegate_agent_id") == Some(ctx.user_id)
                && matches!(r.get("archived_at"), Some(Value::Null))
        })
        .filter(|r| {
            r.id_field("state_id")
                .and_then(|s| v.get(ModelKind::WorkflowState, s))
                .is_none_or(|s| s.int("kind") < STATE_DONE)
        })
        .map(|r| issue_json(&v, r))
        .collect();
    Ok(Json(json!({ "issues": mine })))
}
