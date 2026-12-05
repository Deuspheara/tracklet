//! Whether the caller follows an issue (`IssueSubscription`, TRK-194): set and cleared over the
//! public API (MCP `set_issue_subscription`), and answered with the issue (`get_issue`).
//!
//! Owns: `routes`, `subscription_json`. Entry point: `routes` (merged by `lib.rs`).
//! Depends on: `api` (view, writes), the same pipeline and permissions.
use crate::api::{View, Ws, resolve_issue, run};
use crate::api_doc::ErrorBody;
use crate::api_planning::context;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::put,
};
use model::*;
use protocol::Op;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::ToSchema;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/issues/{id}/subscription",
        put(set_subscription).delete(clear_subscription),
    )
}

/// Whether `me` follows `issue`: `{subscribed, explicit}`. Their own choice decides when they made
/// one (`explicit`); else they follow what they made, have, commented on or were notified about,
/// as My issues, Subscribed lists it. (Comment and status notifications reach only the creator,
/// the assignee and subscribers: `sync_server`'s `audience`.)
pub(crate) fn subscription_json(v: &View, issue: &Row, me: Uuid) -> J {
    let chosen = v
        .get(
            ModelKind::IssueSubscription,
            issue_subscription_id(me, issue.id),
        )
        .and_then(|r| r.get("subscribed"))
        .map(|s| s == &Value::Bool(true));
    let implicit = || {
        issue.id_field("creator_id") == Some(me)
            || issue.id_field("assignee_id") == Some(me)
            || v.of(ModelKind::Comment).any(|c| {
                c.id_field("issue_id") == Some(issue.id) && c.id_field("author_id") == Some(me)
            })
            || v.of(ModelKind::Notification).any(|n| {
                n.id_field("user_id") == Some(me) && n.id_field("issue_id") == Some(issue.id)
            })
    };
    json!({ "subscribed": chosen.unwrap_or_else(implicit), "explicit": chosen.is_some() })
}

/// Follow an issue, or stop following it.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionBody {
    /// The workspace; a token kept to one workspace may leave it out.
    pub workspace: Option<Uuid>,
    /// `true` to hear of the issue's comments and status changes; `false` to stop, even for an
    /// issue you made or have. Assignments and mentions always reach you.
    pub subscribed: bool,
}

#[utoipa::path(
    put, path = "/api/v1/issues/{id}/subscription", operation_id = "setIssueSubscription", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12.")),
    request_body = SubscriptionBody,
    responses((status = 200, description = "`{subscribed, explicit}`: whether you follow the issue now, and that your choice decided it.", body = Object),
        (status = 400, description = "A missing workspace.", body = ErrorBody),
        (status = 404, description = "No such issue.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn set_subscription(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Json(b): Json<SubscriptionBody>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, b.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let row_id = issue_subscription_id(ctx.user_id, issue.id);
    let row = IssueSubscription {
        id: row_id,
        user_id: ctx.user_id,
        issue_id: issue.id,
        subscribed: b.subscribed,
        updated_at: st.engine.clock.now_ms(),
    };
    let fields = row.to_fields();
    let mut choice = fields.clone();
    choice.retain(|k, _| matches!(k.as_str(), "subscribed" | "updated_at"));
    // Made if missing (a second insert keeps what is there), then set: a row another device made
    // in between still takes this choice.
    let ops = vec![
        Op::Insert {
            model: ModelKind::IssueSubscription,
            id: row_id,
            fields,
        },
        Op::Update {
            model: ModelKind::IssueSubscription,
            id: row_id,
            fields: choice,
        },
    ];
    run(&st, &ctx, ops).await?;
    reply(&st, &a, ctx.workspace_id, issue.id).await
}

#[utoipa::path(
    delete, path = "/api/v1/issues/{id}/subscription", operation_id = "clearIssueSubscription", tag = "issues",
    params(("id" = String, Path, description = "Issue id or identifier, such as ENG-12."), Ws),
    responses((status = 200, description = "`{subscribed, explicit}` by the implicit rule again: you hear of the issues you created or are assigned, and My issues, Subscribed also lists those you commented on or were notified about.", body = Object),
        (status = 400, description = "A missing workspace.", body = ErrorBody),
        (status = 404, description = "No such issue, or no choice of yours on it.", body = ErrorBody),
        (status = 422, description = "The change was refused.", body = ErrorBody))
)]
async fn clear_subscription(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let issue = resolve_issue(&v, &id).ok_or_else(|| ApiError::not_found("issue not found"))?;
    let row_id = issue_subscription_id(ctx.user_id, issue.id);
    if v.get(ModelKind::IssueSubscription, row_id).is_none() {
        return Err(ApiError::not_found(
            "no subscription choice of yours on this issue",
        ));
    }
    let op = Op::Delete {
        model: ModelKind::IssueSubscription,
        id: row_id,
    };
    run(&st, &ctx, vec![op]).await?;
    reply(&st, &a, ctx.workspace_id, issue.id).await
}

/// Whether the caller follows the issue after a change.
async fn reply(st: &AppState, a: &Authed, ws: Uuid, issue: Uuid) -> ApiResult<Json<J>> {
    let (ctx, v) = context(st, a, Some(ws)).await?;
    let row = v
        .get(ModelKind::Issue, issue)
        .ok_or_else(|| ApiError::not_found("issue not found"))?;
    Ok(Json(subscription_json(&v, row, ctx.user_id)))
}
