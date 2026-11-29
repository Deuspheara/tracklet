//! The caller's notifications: read them, mark them read, put them away.
//!
//! Archiving is a row of its own (`NotificationState`), as on the desktop, so both agree.
//! Owns: the `/api/web/workspaces/{ws}/inbox` routes.
use super::common::ErrorBody;
use super::issues::dto::IssueLink;
use super::issues::present;
use super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{
    Json,
    extract::{Path, Query},
};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Most notifications listed.
const LISTED: usize = 200;

#[derive(Serialize, ToSchema)]
pub struct InboxItem {
    pub id: Uuid,
    /// 0 assigned, 1 mentioned, 2 status, 3 comment, 4 reminder, 6 reaction, 7 document.
    pub kind: i64,
    /// The issue or document it is about.
    pub title: String,
    /// Absent when it is not about an issue.
    pub issue: Option<IssueLink>,
    /// The document it is about, when it is about one.
    pub document_id: Option<Uuid>,
    pub actor_id: Uuid,
    pub created_at: i64,
    pub read: bool,
    /// Hidden until then, when that is still ahead.
    pub snoozed_until: Option<i64>,
    /// What the rule for "priority" notifications and the filters look at.
    pub from_agent: bool,
    /// The issue's, 0 to 4; absent when it is not about an issue.
    pub priority: Option<i64>,
    pub project_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Inbox {
    /// Newest first.
    pub items: Vec<InboxItem>,
    pub unread: usize,
    /// How many are snoozed and not listed.
    pub snoozed: usize,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_inbox))
        .routes(routes!(mark_all_read))
        .routes(routes!(mark_notification))
        .routes(routes!(snooze_notification))
        .routes(routes!(archive_notification))
}

/// Until when a notification is snoozed, if that is still ahead.
fn snoozed_until(ws: &Workspace, notification: Uuid) -> Option<i64> {
    ws.row(
        ModelKind::NotificationState,
        notification_state_id(notification),
    )?
    .get("snoozed_until")
    .and_then(Value::as_int)
    .filter(|until| *until > ws.now_ms())
}

/// The caller's notifications not put away, newest first, the snoozed among them.
fn kept(ws: &Workspace) -> Vec<&Row> {
    let mut rows: Vec<&Row> = ws
        .rows_of(ModelKind::Notification, "user_id", ws.user_id())
        .filter(|n| {
            ws.row(ModelKind::NotificationState, notification_state_id(n.id))
                .is_none_or(|state| state.get("archived_at").is_none_or(Value::is_null))
        })
        .collect();
    rows.sort_by_key(|n| std::cmp::Reverse((n.int("created_at"), n.id)));
    rows
}

fn unread(n: &Row) -> bool {
    n.get("read_at").is_none_or(Value::is_null)
}

/// How many notifications the inbox shows unread: the number beside it.
pub fn unread_count(ws: &Workspace) -> usize {
    kept(ws)
        .into_iter()
        .filter(|n| unread(n) && snoozed_until(ws, n.id).is_none())
        .count()
}

fn inbox(ws: &Workspace, with_snoozed: bool) -> Inbox {
    let (hidden, shown): (Vec<&Row>, Vec<&Row>) = kept(ws)
        .into_iter()
        .partition(|n| snoozed_until(ws, n.id).is_some());
    let unread = shown.iter().filter(|n| unread(n)).count();
    let snoozed = hidden.len();
    let mut rows = shown;
    if with_snoozed {
        rows.extend(hidden);
        rows.sort_by_key(|n| std::cmp::Reverse((n.int("created_at"), n.id)));
    }
    Inbox {
        unread,
        snoozed,
        items: rows
            .into_iter()
            .filter_map(|n| item(ws, n))
            .take(LISTED)
            .collect(),
    }
}

/// `None` when what it is about is gone or out of reach.
fn item(ws: &Workspace, n: &Row) -> Option<InboxItem> {
    let kind = n.int("kind");
    let about = n.id_field("issue_id")?;
    let issue = if kind == NOTIFICATION_DOCUMENT {
        None
    } else {
        Some(ws.row(ModelKind::Issue, about)?)
    };
    let title = match issue {
        Some(issue) => issue.str("title").to_string(),
        None => ws.row(ModelKind::Document, about)?.str("title").to_string(),
    };
    let actor_id = n.id_field("actor_id").unwrap_or_default();
    Some(InboxItem {
        id: n.id,
        kind,
        title,
        issue: issue.map(|issue| present::link(ws, issue)),
        document_id: issue.is_none().then_some(about),
        actor_id,
        created_at: n.int("created_at"),
        read: !unread(n),
        snoozed_until: snoozed_until(ws, n.id),
        from_agent: ws
            .row(ModelKind::User, actor_id)
            .is_some_and(|u| u.int("kind") == USER_AGENT),
        priority: issue.map(|i| i.int("priority")),
        project_id: issue.and_then(|i| i.id_field("project_id")),
    })
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct InboxParams {
    /// List the snoozed notifications too.
    #[serde(default)]
    snoozed: bool,
}

/// Your notifications.
#[utoipa::path(get, path = "/workspaces/{ws}/inbox", operation_id = "getInbox",
    params(("ws" = Uuid, Path), InboxParams),
    responses((status = 200, body = Inbox), (status = 401, body = ErrorBody)))]
async fn list_inbox(ws: Workspace, Query(q): Query<InboxParams>) -> Json<Inbox> {
    Json(inbox(&ws, q.snoozed))
}

fn set_read(notification: Uuid, at: Option<i64>) -> Op {
    Op::Update {
        model: ModelKind::Notification,
        id: notification,
        fields: Fields::from([("read_at".to_string(), at.map_or(Value::Null, Value::Int))]),
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ReadAllParams {
    /// List the snoozed notifications too.
    #[serde(default)]
    snoozed: bool,
    /// Only those made by then, in milliseconds since 1970: what arrived since was not seen.
    through: Option<i64>,
}

/// Mark everything in the inbox read.
#[utoipa::path(post, path = "/workspaces/{ws}/inbox/read-all", operation_id = "markInboxRead",
    params(("ws" = Uuid, Path), ReadAllParams),
    responses((status = 200, body = Inbox), (status = 401, body = ErrorBody)))]
async fn mark_all_read(
    mut ws: Workspace,
    Query(q): Query<ReadAllParams>,
) -> ApiResult<Json<Inbox>> {
    let now = ws.now_ms();
    let ops: Vec<Op> = kept(&ws)
        .into_iter()
        .filter(|n| unread(n) && snoozed_until(&ws, n.id).is_none())
        .filter(|n| {
            q.through
                .is_none_or(|through| n.int("created_at") <= through)
        })
        .map(|n| set_read(n.id, Some(now)))
        .collect();
    // The engine bounds how much one write holds.
    for batch in ops.chunks(100) {
        ws.write(batch.to_vec()).await?;
    }
    Ok(Json(inbox(&ws, q.snoozed)))
}

#[derive(Deserialize)]
struct NotificationPath {
    notification: Uuid,
}

/// The caller's own notification `id`.
fn own(ws: &Workspace, id: Uuid) -> ApiResult<&Row> {
    ws.row(ModelKind::Notification, id)
        .filter(|n| n.id_field("user_id") == Some(ws.user_id()))
        .ok_or_else(|| ApiError::not_found("notification not found"))
}

#[derive(Deserialize, ToSchema)]
pub struct ReadMark {
    pub read: bool,
}

/// Mark one notification read or unread.
#[utoipa::path(put, path = "/workspaces/{ws}/inbox/{notification}", operation_id = "markNotification",
    params(("ws" = Uuid, Path), ("notification" = Uuid, Path), InboxParams),
    request_body = ReadMark,
    responses((status = 200, body = Inbox), (status = 404, body = ErrorBody)))]
async fn mark_notification(
    mut ws: Workspace,
    Path(p): Path<NotificationPath>,
    Query(q): Query<InboxParams>,
    Json(b): Json<ReadMark>,
) -> ApiResult<Json<Inbox>> {
    let row = own(&ws, p.notification)?;
    if unread(row) == b.read {
        let op = set_read(p.notification, b.read.then(|| ws.now_ms()));
        ws.write(vec![op]).await?;
    }
    Ok(Json(inbox(&ws, q.snoozed)))
}

/// Set fields of the row that says what you did with a notification, making it if need be.
fn state_op(ws: &Workspace, notification: Uuid, fields: Fields) -> Op {
    let id = notification_state_id(notification);
    if ws.row(ModelKind::NotificationState, id).is_some() {
        return Op::Update {
            model: ModelKind::NotificationState,
            id,
            fields,
        };
    }
    let mut state = NotificationState {
        id,
        user_id: ws.user_id(),
        notification_id: notification,
        snoozed_until: None,
        archived_at: None,
    }
    .to_fields();
    state.extend(fields);
    Op::Insert {
        model: ModelKind::NotificationState,
        id,
        fields: state,
    }
}

/// Put a notification away.
#[utoipa::path(delete, path = "/workspaces/{ws}/inbox/{notification}", operation_id = "archiveNotification",
    params(("ws" = Uuid, Path), ("notification" = Uuid, Path), InboxParams),
    responses((status = 200, body = Inbox), (status = 404, body = ErrorBody)))]
async fn archive_notification(
    mut ws: Workspace,
    Path(p): Path<NotificationPath>,
    Query(q): Query<InboxParams>,
) -> ApiResult<Json<Inbox>> {
    own(&ws, p.notification)?;
    let archived = Value::Int(ws.now_ms());
    let fields = Fields::from([("archived_at".to_string(), archived)]);
    let op = state_op(&ws, p.notification, fields);
    ws.write(vec![op]).await?;
    Ok(Json(inbox(&ws, q.snoozed)))
}

#[derive(Deserialize, ToSchema)]
pub struct Snooze {
    /// Milliseconds since 1970; absent to bring it back now.
    pub until: Option<i64>,
}

/// Hide a notification until later, or bring it back.
#[utoipa::path(put, path = "/workspaces/{ws}/inbox/{notification}/snooze", operation_id = "snoozeNotification",
    params(("ws" = Uuid, Path), ("notification" = Uuid, Path), InboxParams),
    request_body = Snooze,
    responses((status = 200, body = Inbox), (status = 404, body = ErrorBody)))]
async fn snooze_notification(
    mut ws: Workspace,
    Path(p): Path<NotificationPath>,
    Query(q): Query<InboxParams>,
    Json(b): Json<Snooze>,
) -> ApiResult<Json<Inbox>> {
    own(&ws, p.notification)?;
    let until = b.until.map_or(Value::Null, Value::Int);
    let fields = Fields::from([("snoozed_until".to_string(), until)]);
    let op = state_op(&ws, p.notification, fields);
    ws.write(vec![op]).await?;
    Ok(Json(inbox(&ws, q.snoozed)))
}
