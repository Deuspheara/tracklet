//! Writes through the mutation pipeline: run operations, create an issue, add a comment.
//!
//! Owns: `run`, `NewIssue`, `create_in`, `comment_in`.
//! Must not: write any other way than through the engine, which checks permissions.
use super::resolve::resolve_state;
use super::*;
use crate::api_issue_fields::Planning;
use crate::api_projects::{milestone_op, resolve_labels, resolve_project};

pub(crate) async fn run(st: &AppState, ctx: &sync_server::AuthCtx, ops: Vec<Op>) -> ApiResult<i64> {
    let mut acting = ctx.clone();
    if let Some(token) = ctx.token
        && decided_by_a_person(st, token).await?
    {
        acting.token = None;
    }
    let tx = mk_tx(ops);
    let tx_id = tx.tx_id;
    if let Some(token) = ctx.token {
        crate::change_origins::record(st, ctx.workspace_id, tx_id, token).await?;
    }
    match st.engine.mutate(&acting, tx).await? {
        ServerMsg::Ack { sync_id, .. } => {
            if ctx.token.is_some() {
                crate::change_origins::settle(st, ctx.workspace_id, tx_id, sync_id).await?;
            }
            // The change is made: failing here would have the client make it twice.
            if let Some(token) = ctx.token
                && let Err(e) =
                    crate::change_authors::of_write(st, ctx.workspace_id, tx_id, sync_id, token)
                        .await
            {
                tracing::warn!(error = %e, "a change's author was not noted");
            }
            Ok(sync_id)
        }
        ServerMsg::Nack { error, .. } if error == sync_server::NOT_ITS_OWN => {
            Err(ApiError::forbidden(sync_server::NOT_ITS_OWN))
        }
        ServerMsg::Nack { error, .. } => Err(ApiError(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            error,
        )),
        _ => Err(ApiError::internal("unexpected reply")),
    }
}

/// Whether `token` carries out what a person decided: a gate run of a call they approved, or
/// of one they are undoing. The engine then treats the write as theirs and not a key's.
async fn decided_by_a_person(st: &AppState, token: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(
             SELECT 1 FROM api_tokens t JOIN ai_tool_calls c ON c.id = t.call_id
             WHERE t.id = $1 AND t.kind = 'run'
               AND (c.status = 'done' OR EXISTS(
                 SELECT 1 FROM ai_approvals a WHERE a.call_id = c.id AND a.status = 'approved'))
           ) AS "person!""#,
        token
    )
    .fetch_one(&st.pg)
    .await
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
