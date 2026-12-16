//! What the workspace used this month, in one small answer for the app's rail: mails sent,
//! agent actions done, and the agent approvals that wait for you. Read only.
//!
//! A limit is `null` while no plan sets one: the app shows no ceiling, never an invented one.
//! Owns: `GET /api/web/workspaces/{ws}/usage`. Depends on: `mail_count` (the `mail_counts` table).
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::authz;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// A count over the month, and the most the plan allows.
#[derive(Serialize, ToSchema)]
pub struct Meter {
    pub used: i64,
    /// `null`: no ceiling is set.
    pub limit: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct Usage {
    /// The month counted, in UTC: `2026-12`.
    pub period: String,
    /// Mails sent for this workspace.
    pub mails: Meter,
    /// Changes agents made in this workspace.
    pub agent_actions: Meter,
    /// Agent approvals waiting: all of them for an admin, your own for anyone else.
    pub approvals_pending: i64,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(usage))
}

/// The month's use of mails and agent actions, and the approvals that wait.
#[utoipa::path(get, path = "/workspaces/{ws}/usage", operation_id = "getUsage",
    params(("ws" = Uuid, Path)),
    responses((status = 200, body = Usage), (status = 401, body = ErrorBody)))]
async fn usage(ws: Workspace) -> ApiResult<Json<Usage>> {
    let admin = authz::is_admin(ws.role());
    let m = crate::usage::month(&ws.state().pg, ws.id(), admin, ws.auth.account_id).await?;
    Ok(Json(Usage {
        period: m.period,
        mails: Meter {
            used: m.mails,
            limit: None,
        },
        agent_actions: Meter {
            used: m.actions,
            limit: None,
        },
        approvals_pending: m.pending,
    }))
}
