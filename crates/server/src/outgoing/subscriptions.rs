//! REST hooks of the public API (ADR 0027): a member whose key or connected app holds the
//! `webhooks` scope subscribes an address to issue, comment or project events, delivered with
//! the member's own view; and the polling lists whose items have the same shape as a delivery.
//!
//! Owns: `GET|POST /api/v1/webhooks`, `DELETE /api/v1/webhooks/{id}`,
//! `GET /api/v1/triggers/{event}` (new items, or updated ones from the change log).
//! Tables: `webhooks` (kind `subscription`).
//! Not allowed: seeing or removing another key's or app's subscriptions; a private address
//! unless the server allows them and the subscriber administers the workspace.
use super::admin::{checked_events, server_key};
use super::filter::Filter;
use super::{EVENTS, address, secret_of};
use super::{polling, store};
use crate::api::{Ws, resolve_ws, view};
use crate::api_doc::ErrorBody;
use crate::authz;
use crate::change_origins::Origin;
use crate::error::*;
use crate::github::secret;
use crate::state::{AppState, Authed};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get},
};
use model::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sqlx::Row as _;
use sync_server::{Scope, Store};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Most subscriptions one key or app holds.
const PER_OWNER: i64 = 25;
/// Most subscriptions one person holds in a workspace.
const PER_PERSON: i64 = 100;
/// Most subscriptions in a workspace.
const PER_WORKSPACE: i64 = 500;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/webhooks", get(list).post(subscribe))
        .route("/api/v1/webhooks/{id}", delete(unsubscribe))
        .route("/api/v1/triggers/{event}", get(latest))
}

/// What owns a subscription made with `a`: its app, or else its key.
fn owner_of(a: &Authed) -> ApiResult<Origin> {
    if let Some(g) = a.oauth_grant() {
        return Ok(Origin::Grant(g.id));
    }
    if a.kind == "personal" || a.kind == "agent" {
        return Ok(Origin::Key(a.token_id));
    }
    Err(ApiError::forbidden(
        "subscribe with an API key or a connected app",
    ))
}

fn needs_scope(a: &Authed) -> ApiResult<()> {
    authz::require_scope(
        a.scopes,
        Scope::Webhooks,
        "the `webhooks` scope is required",
    )
}

fn split(o: Origin) -> (Option<Uuid>, Option<Uuid>) {
    match o {
        Origin::Grant(g) => (Some(g), None),
        Origin::Key(k) => (None, Some(k)),
    }
}

/// A list of words, or one string of words separated by commas: what a no-code tool sends for a
/// field that may hold several values and may be empty. Blank words are left out.
#[derive(Deserialize, ToSchema, Default)]
#[serde(untagged)]
enum Words {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

impl Words {
    fn list(&self) -> Vec<String> {
        match self {
            Words::None => vec![],
            Words::One(s) => s
                .split(',')
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect(),
            Words::Many(v) => v
                .iter()
                .map(|w| w.trim())
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[schema(as = NewWebhook)]
struct New {
    #[serde(alias = "target_url")]
    url: String,
    events: Vec<String>,
    /// Only the issues (and their comments) of this team.
    #[serde(default)]
    team: Option<Uuid>,
    /// Only these: `create`, `update` and/or `remove`. All when empty. A list, or words
    /// separated by commas.
    #[serde(default)]
    actions: Words,
    /// Only issues (and comments on issues) in these workflow states, by id or name.
    #[serde(default)]
    state: Words,
    /// Only projects with these statuses (`backlog`, `planned`, `in_progress`, `completed`,
    /// `canceled`).
    #[serde(default)]
    status: Words,
    /// Of updates, only those that changed one of these fields (`state_id`, `priority`, …).
    #[serde(default)]
    changed: Words,
    #[serde(default)]
    workspace: Option<Uuid>,
}

/// `POST /api/v1/webhooks`: subscribe an address. It hears of changes made from now on.
#[utoipa::path(
    post, path = "/api/v1/webhooks", operation_id = "subscribeWebhook", tag = "webhooks",
    request_body = New,
    responses((status = 200, description = "The subscription, with the `secret` its deliveries are signed with (shown once).", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON, a refused address, an unknown event or team, or too many subscriptions.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema.", body = ErrorBody))
)]
async fn subscribe(
    State(st): State<AppState>,
    a: Authed,
    Json(new): Json<New>,
) -> ApiResult<Json<J>> {
    needs_scope(&a)?;
    let owner = owner_of(&a)?;
    let ws = resolve_ws(
        &a,
        &Ws {
            workspace: new.workspace,
        },
    )?;
    let ctx = st.ctx_for(&a, ws).await?;
    let key = server_key(&st)?;
    let (url, events, filter) = checked(&st, &ctx, &new).await?;
    within_limits(&st, ws, split(owner), a.account_id).await?;
    let (id, salt) = (Uuid::now_v7(), secret::new_salt());
    let from = st
        .store
        .last_sync_id(ws)
        .await
        .map_err(ApiError::internal)?;
    let created = st.engine.clock.now_ms();
    let stored = store::New {
        id,
        workspace: ws,
        url: url.as_str(),
        events: &events,
        salt: &salt,
        by: a.account_id,
        created_at: created,
        cursor: from,
    };
    store::subscribe(&st.pg, stored, split(owner), &filter).await?;
    Ok(Json(json!({
        "id": id,
        "url": url.as_str(),
        "events": events,
        "team": new.team,
        "actions": filter.actions,
        "state": filter.states,
        "status": filter.statuses,
        "changed": filter.changed,
        "workspace_id": ws,
        "created_at": created,
        "secret": secret_of(key, ws, id, &salt),
    })))
}

/// The address, events and filter asked for, as the subscriber may have them.
async fn checked(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    new: &New,
) -> ApiResult<(url::Url, Vec<String>, Filter)> {
    let role = st.engine.principal(ctx).await?.role;
    let private_ok = st.cfg.webhook_allow_private && authz::is_admin(role);
    let url = address::check(new.url.trim(), private_ok).map_err(ApiError::bad)?;
    let events = checked_events(&new.events)?;
    let seen = view(st, ctx).await?;
    if let Some(team) = new.team {
        seen.get(ModelKind::Team, team)
            .ok_or_else(|| ApiError::bad("no such team"))?;
    }
    let filter = Filter::checked(
        &seen,
        &events,
        new.team,
        &new.actions.list(),
        &new.state.list(),
        &new.status.list(),
        &new.changed.list(),
    )?;
    Ok((url, events, filter))
}

async fn within_limits(
    st: &AppState,
    ws: Uuid,
    owner: store::Owner,
    person: Uuid,
) -> ApiResult<()> {
    let (own, person, everyone) = store::subscription_counts(&st.pg, ws, owner, person).await?;
    if own >= PER_OWNER || person >= PER_PERSON || everyone >= PER_WORKSPACE {
        return Err(ApiError::bad(format!(
            "at most {PER_OWNER} subscriptions per key or app, {PER_PERSON} per person and \
             {PER_WORKSPACE} per workspace"
        )));
    }
    Ok(())
}

/// `GET /api/v1/webhooks`: this key's or app's subscriptions.
#[utoipa::path(
    get, path = "/api/v1/webhooks", operation_id = "listWebhooks", tag = "webhooks",
    params(Ws),
    responses((status = 200, description = "This key's or app's `webhooks`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn list(State(st): State<AppState>, a: Authed, Query(q): Query<Ws>) -> ApiResult<Json<J>> {
    needs_scope(&a)?;
    let (grant, token) = split(owner_of(&a)?);
    let ws = resolve_ws(&a, &q)?;
    st.ctx_for(&a, ws).await?;
    let rows = store::subscriptions(&st.pg, ws, (grant, token)).await?;
    let hooks: Vec<J> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "url": r.get::<String, _>("url"),
                "events": r.get::<Vec<String>, _>("events"),
                "team": r.get::<Option<Uuid>, _>("team_id"),
                "actions": r.get::<Vec<String>, _>("actions"),
                "state": r.get::<Vec<String>, _>("states"),
                "status": r.get::<Vec<String>, _>("statuses"),
                "changed": r.get::<Vec<String>, _>("changed"),
                "created_at": r.get::<i64, _>("created_at"),
            })
        })
        .collect();
    Ok(Json(json!({ "webhooks": hooks })))
}

/// `DELETE /api/v1/webhooks/{id}`: one of this key's or app's subscriptions.
#[utoipa::path(
    delete, path = "/api/v1/webhooks/{id}", operation_id = "unsubscribeWebhook", tag = "webhooks",
    params(("id" = Uuid, Path, description = "The subscription id.")),
    responses((status = 200, description = "`deleted`.", body = Object),
        (status = 404, description = "No such subscription of this key or app.", body = ErrorBody))
)]
async fn unsubscribe(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<J>> {
    needs_scope(&a)?;
    let (grant, token) = split(owner_of(&a)?);
    if !store::unsubscribe(&st.pg, id, (grant, token)).await? {
        return Err(ApiError::not_found("no such webhook"));
    }
    Ok(Json(json!({ "deleted": true })))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct Latest {
    #[serde(default)]
    workspace: Option<Uuid>,
    /// Only the issues (and their comments) of this team.
    #[serde(default)]
    pub(super) team: Option<Uuid>,
    /// `create` (the default: the newest items) or `update` (the latest changes of existing
    /// ones, from the change log).
    #[serde(default)]
    action: Option<String>,
    /// Workflow states of issues and comments, by id or name, separated by commas.
    #[serde(default)]
    pub(super) state: Option<String>,
    /// Project statuses, separated by commas.
    #[serde(default)]
    pub(super) status: Option<String>,
    /// Of updates, only those that changed one of these fields, separated by commas.
    #[serde(default)]
    pub(super) changed: Option<String>,
}

/// `GET /api/v1/triggers/{event}`: the latest issues, comments or projects as deliveries of a
/// subscription would carry them, newest first: what a platform polls, or shows as a sample,
/// when it cannot be called. `action=create` (the default) lists the newest items, not the
/// archived; `action=update` lists the latest changes of existing ones, one item per change
/// (transaction) with an `id` made from the item and the change, as a delivery would tell them:
/// those of trashed or archived items too, and `changed` says what that change changed.
#[utoipa::path(
    get, path = "/api/v1/triggers/{event}", operation_id = "listTriggerSamples", tag = "webhooks",
    params(("event" = String, Path, description = "`issue`, `comment` or `project`."), Latest),
    responses((status = 200, description = "The latest `items`, newest first, shaped as deliveries.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such event.", body = ErrorBody))
)]
async fn latest(
    State(st): State<AppState>,
    a: Authed,
    Path(event): Path<String>,
    Query(q): Query<Latest>,
) -> ApiResult<Json<J>> {
    let kind = EVENTS
        .into_iter()
        .find(|e| *e == event)
        .ok_or_else(|| ApiError::not_found("no such event: issue, comment or project"))?;
    let ws = resolve_ws(
        &a,
        &Ws {
            workspace: q.workspace,
        },
    )?;
    let ctx = st.ctx_for(&a, ws).await?;
    let seen = view(&st, &ctx).await?;
    let updates = match q.action.as_deref() {
        None | Some("create") => false,
        Some("update") => true,
        Some(_) => return Err(ApiError::bad("`action` is `create` or `update`")),
    };
    let items = polling::items(&st, &ctx, &seen, ws, kind, &q, updates).await?;
    Ok(Json(json!({ "items": items })))
}
