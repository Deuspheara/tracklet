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
use crate::api::{View, Ws, resolve_ws, view};
use crate::api_doc::ErrorBody;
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
/// Items a polling list answers.
const LATEST: usize = 50;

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
    if !a.scopes.has(Scope::Webhooks) {
        return Err(ApiError::forbidden("the `webhooks` scope is required"));
    }
    Ok(())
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
    let role = st.engine.principal(&ctx).await?.role.unwrap_or(0);
    let private_ok = st.cfg.webhook_allow_private && role >= ROLE_ADMIN;
    let url = address::check(new.url.trim(), private_ok).map_err(ApiError::bad)?;
    let events = checked_events(&new.events)?;
    let seen = view(&st, &ctx).await?;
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
    let (grant, token) = split(owner);
    let counts = sqlx::query(
        "SELECT
             count(*) FILTER (WHERE grant_id IS NOT DISTINCT FROM $2 AND token_id IS NOT DISTINCT FROM $3) AS own,
             count(*) FILTER (WHERE created_by = $4) AS person,
             count(*) AS everyone
         FROM webhooks WHERE workspace_id = $1 AND kind = 'subscription'",
    )
    .bind(ws)
    .bind(grant)
    .bind(token)
    .bind(a.account_id)
    .fetch_one(&st.pg)
    .await?;
    let full = counts.get::<i64, _>("own") >= PER_OWNER
        || counts.get::<i64, _>("person") >= PER_PERSON
        || counts.get::<i64, _>("everyone") >= PER_WORKSPACE;
    if full {
        return Err(ApiError::bad(format!(
            "at most {PER_OWNER} subscriptions per key or app, {PER_PERSON} per person and \
             {PER_WORKSPACE} per workspace"
        )));
    }
    let (id, salt) = (Uuid::now_v7(), secret::new_salt());
    let from = st
        .store
        .last_sync_id(ws)
        .await
        .map_err(ApiError::internal)?;
    let created = st.engine.clock.now_ms();
    sqlx::query(
        "INSERT INTO webhooks
             (id, workspace_id, url, events, secret_salt, created_by, created_at, cursor, kind,
              grant_id, token_id, team_id, actions, states, statuses, changed)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'subscription', $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(id)
    .bind(ws)
    .bind(url.as_str())
    .bind(&events)
    .bind(&salt)
    .bind(a.account_id)
    .bind(created)
    .bind(from)
    .bind(grant)
    .bind(token)
    .bind(new.team)
    .bind(&filter.actions)
    .bind(&filter.states)
    .bind(&filter.statuses)
    .bind(&filter.changed)
    .execute(&st.pg)
    .await?;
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
    let rows = sqlx::query(
        "SELECT id, url, events, team_id, created_at, actions, states, statuses, changed FROM webhooks
         WHERE workspace_id = $1 AND kind = 'subscription'
           AND grant_id IS NOT DISTINCT FROM $2 AND token_id IS NOT DISTINCT FROM $3
         ORDER BY created_at, id",
    )
    .bind(ws)
    .bind(grant)
    .bind(token)
    .fetch_all(&st.pg)
    .await?;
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
    let gone = sqlx::query(
        "DELETE FROM webhooks WHERE id = $1 AND kind = 'subscription'
           AND grant_id IS NOT DISTINCT FROM $2 AND token_id IS NOT DISTINCT FROM $3",
    )
    .bind(id)
    .bind(grant)
    .bind(token)
    .execute(&st.pg)
    .await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::not_found("no such webhook"));
    }
    Ok(Json(json!({ "deleted": true })))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Latest {
    #[serde(default)]
    workspace: Option<Uuid>,
    /// Only the issues (and their comments) of this team.
    #[serde(default)]
    team: Option<Uuid>,
    /// `create` (the default: the newest items) or `update` (the latest changes of existing
    /// ones, from the change log).
    #[serde(default)]
    action: Option<String>,
    /// Workflow states of issues and comments, by id or name, separated by commas.
    #[serde(default)]
    state: Option<String>,
    /// Project statuses, separated by commas.
    #[serde(default)]
    status: Option<String>,
    /// Of updates, only those that changed one of these fields, separated by commas.
    #[serde(default)]
    changed: Option<String>,
}

/// Comma separated words of a query value.
fn listed(v: &Option<String>) -> Vec<String> {
    v.as_deref()
        .map(|v| {
            v.split(',')
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Changes read from the end of the log for the `update` list.
const LOG_WINDOW: i64 = 2_000;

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
    let filter = Filter::checked(
        &seen,
        &[kind.to_string()],
        q.team,
        &[],
        &listed(&q.state),
        &listed(&q.status),
        &listed(&q.changed),
    )?;
    let model = match kind {
        "issue" => ModelKind::Issue,
        "comment" => ModelKind::Comment,
        _ => ModelKind::Project,
    };
    let items = if updates {
        updated(&st, &ctx, &seen, ws, kind, &filter).await?
    } else {
        created(&seen, ws, kind, model, &filter)
    };
    Ok(Json(json!({ "items": items })))
}

/// The newest items, as `create` deliveries.
fn created(seen: &View, ws: Uuid, kind: &str, model: ModelKind, filter: &Filter) -> Vec<J> {
    let mut rows: Vec<&Row> = seen
        .of(model)
        .filter(|r| {
            r.get("archived_at")
                .is_none_or(|v| matches!(v, Value::Null))
        })
        .filter(|r| {
            filter.allows(
                kind,
                "create",
                &super::events::facts(seen, model, r.id),
                &[],
            )
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse((r.int("created_at"), r.id)));
    rows.into_iter()
        .take(LATEST)
        .filter_map(|r| {
            let data = super::events::data(seen, model, r.id)?;
            Some(json!({
                "id": r.id,
                "version": super::queue::VERSION,
                "event": kind,
                "action": "create",
                "workspace_id": ws,
                "sync_id": null,
                "actor_id": r.id_field("creator_id").or(r.id_field("author_id")),
                "origin": null,
                "created_at": r.int("created_at"),
                "changed": [],
                "data": data,
            }))
        })
        .collect()
}

/// The latest changes of existing items, as `update` deliveries, from the end of the log.
async fn updated(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    seen: &View,
    ws: Uuid,
    kind: &str,
    filter: &Filter,
) -> ApiResult<Vec<J>> {
    let principal = st.engine.principal(ctx).await?;
    let last = st
        .store
        .last_sync_id(ws)
        .await
        .map_err(ApiError::internal)?;
    let oldest = st
        .store
        .min_retained(ws)
        .await
        .map_err(ApiError::internal)?;
    let after = (last - LOG_WINDOW).max(oldest);
    let actions: Vec<_> = st
        .store
        .actions(ws, after, last, LOG_WINDOW as usize)
        .await
        .map_err(ApiError::internal)?
        .into_iter()
        // What was made in this stretch is told as an update too, if it was changed after: only
        // the making of the item itself is left out. Moving an issue to the trash makes a row too,
        // and is a change of the issue.
        .filter(|a| a.action != protocol::Action::Insert || a.model == ModelKind::IssueTrash)
        .collect();
    let txs: Vec<Uuid> = actions.iter().map(|a| a.tx_id).collect();
    let origins = crate::change_origins::of_transactions(st, ws, &txs).await?;
    // One transaction at a time, so an item changed twice is two items, each saying what that
    // change changed (the delivery queue gets the same from its cursors).
    let mut by_tx: Vec<(Uuid, Vec<protocol::SyncAction>)> = vec![];
    for a in actions {
        match by_tx.iter_mut().find(|(tx, _)| *tx == a.tx_id) {
            Some((_, list)) => list.push(a),
            None => by_tx.push((a.tx_id, vec![a])),
        }
    }
    let wanted = [kind.to_string()];
    let mut trash = None;
    let mut happened: Vec<super::events::Event> = vec![];
    for (_, list) in &by_tx {
        happened.extend(super::events::events_with(
            seen,
            list,
            &principal.groups,
            &wanted,
            &origins,
            &mut trash,
        ));
    }
    happened.retain(|e| e.action == "update" && filter.allows_event(e));
    happened.sort_by_key(|e| std::cmp::Reverse(e.sync_id));
    Ok(happened
        .into_iter()
        .take(LATEST)
        .map(|e| {
            let item = e.data["id"].as_str().unwrap_or_default();
            let id = Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("{ws}/{item}/{}", e.sync_id).as_bytes(),
            );
            super::queue::body(id, ws, &e)
        })
        .collect())
}
