//! Issue routes: search, read, create, change, move, comment, delegated.
//!
//! Owns: the handlers of `/api/v1/issues` and `/api/v1/me/delegated`.
//! Must not: write any other way than `run`, `create_in` and `comment_in`.
use super::resolve::resolve_issue;
use super::*;
use crate::api_issue_fields::brief;

#[utoipa::path(
    get, path = "/api/v1/issues", operation_id = "searchIssues", tag = "issues",
    params(SearchQuery),
    responses((status = 200, description = "`issues` (newest first, at most `limit`) and `total`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
pub(crate) async fn search_issues(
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

#[utoipa::path(
    get, path = "/api/v1/issues/{id}", operation_id = "getIssue", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), Ws),
    responses((status = 200, description = "The issue with its comments, relations, attachments, sub-issues, `code_links`: the pull requests (GitHub) and merge requests (GitLab), branches and commits linked to it, each `{forge: github|gitlab, kind: pull_request|branch|commit, repository, number, reference, title, state: open|draft|merged|closed, url}`, `branches`: where people and agents work on it, as `setIssueBranch` answers them, `checkpoints`: where each stands on it and the proof given, as `setIssueCheckpoint` answers them, `description_versions`: how many past versions of the description `listDescriptionVersions` has, and `subscribed`: whether you follow the issue (`setIssueSubscription`).", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody))
)]
pub(crate) async fn get_issue(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let r = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let comments: Vec<J> = v
        .referring(ModelKind::Comment, "issue_id", r.id)
        .into_iter()
        .map(|c| json!({"id": c.id, "author_id": c.id_field("author_id"), "author": c.id_field("author_id").and_then(|u| v.get(ModelKind::User, u)).map(|u| u.str("name").to_string()), "body": match c.get("body") { Some(Value::Bytes(b)) => markdown::markdown_of(b), _ => String::new() }, "created_at": c.int("created_at")}))
        .collect();
    let mut j = issue_json(&v, &r);
    j["comments"] = json!(comments);
    j["relations"] = crate::api_agent::relations_json(&v, r.id);
    j["attachments"] = crate::api_agent::attachments_json(&v, r.id);
    j["deleted"] = json!(v.get(ModelKind::IssueTrash, issue_trash_id(r.id)).is_some());
    j["code_links"] = json!(code_links_json(&v, r.id));
    j["branches"] = json!(crate::api_branch::branches_json(&v, r.id));
    j["checkpoints"] = json!(crate::api_checkpoint::checkpoints_json(&v, r.id));
    j["subscribed"] =
        crate::api_subscription::subscription_json(&v, &r, ctx.user_id)["subscribed"].clone();
    j["description_versions"] = json!(
        v.referring(ModelKind::IssueDescriptionVersion, "issue_id", r.id)
            .len()
    );
    j["sub_issues"] = v
        .referring(ModelKind::Issue, "parent_id", r.id)
        .into_iter()
        .map(|s| issue_json(&v, s))
        .collect();
    Ok(Json(j))
}

#[utoipa::path(
    post, path = "/api/v1/issues", operation_id = "createIssue", tag = "issues",
    request_body = NewIssue,
    responses((status = 200, description = "The new issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
pub(crate) async fn create_issue(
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

#[utoipa::path(
    patch, path = "/api/v1/issues/{id}", operation_id = "updateIssue", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = Patch,
    responses((status = 200, description = "The changed issue.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
pub(crate) async fn update_issue(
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
pub(crate) async fn move_state(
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
pub(crate) async fn add_comment(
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

#[utoipa::path(
    get, path = "/api/v1/me/delegated", operation_id = "listDelegatedIssues", tag = "issues",
    params(Ws),
    responses((status = 200, description = "`issues` delegated to the caller and not done or canceled.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
pub(crate) async fn delegated(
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
