//! Connecting apps by OAuth, as the browser shows it: the consent screen's request and answer,
//! and Settings → Connected apps (list, what each did, revoke). Additive to the web API.
//!
//! Owns: the `/api/web/oauth/requests/*` and `/api/web/connected-apps*` routes.
//! Depends on: `oauth` (requests, grants, revocation).
//! Not allowed: answering a request for a sign-in limited to another workspace, or for scopes
//! wider than asked (`oauth::authorize::approve` refuses both).
use super::common::{Done, ErrorBody};
use super::session::WebAuth;
use crate::oauth::{self, authorize, grants};
use crate::{error::*, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use sync_server::Scopes;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(consent_request))
        .routes(routes!(approve_request))
        .routes(routes!(deny_request))
        .routes(routes!(list_connected_apps))
        .routes(routes!(connected_app_changes))
        .routes(routes!(revoke_connected_app))
}

/// A workspace an app may be connected to.
#[derive(Serialize, ToSchema)]
pub struct ConsentWorkspace {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
}

/// What an app asks for, as the consent screen shows it.
#[derive(Serialize, ToSchema)]
pub struct ConsentRequest {
    pub client_name: String,
    /// Where the answer goes (the redirect address's host); absent for an app on this device.
    pub domain: Option<String>,
    /// The host of the app's metadata document, when it differs from `domain`.
    pub document_host: Option<String>,
    /// Registered by this server or published by the app itself; false for an app that
    /// registered itself, which nothing vouches for.
    pub verified: bool,
    /// `automation` (writes like a key) or `assistant` (its writes follow the agent rules).
    pub kind: String,
    /// `read`, `comment`, `write`, `webhooks`.
    pub scopes: Vec<String>,
    pub workspaces: Vec<ConsentWorkspace>,
}

#[derive(Deserialize, ToSchema)]
pub struct ConsentAnswer {
    pub workspace_id: Uuid,
    /// No more than asked; absent: what was asked.
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
}

/// Where to send the browser next.
#[derive(Serialize, ToSchema)]
pub struct ConsentDone {
    pub redirect_to: String,
}

fn scope_words(s: Scopes) -> Vec<String> {
    s.to_text()
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// What an app that is connecting asks for, and where it may be connected.
#[utoipa::path(get, path = "/oauth/requests/{request}", operation_id = "getConsentRequest",
    params(("request" = String, Path)),
    responses((status = 200, body = ConsentRequest), (status = 404, body = ErrorBody)))]
async fn consent_request(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(request): Path<String>,
) -> ApiResult<Json<ConsentRequest>> {
    let p = authorize::pending(&st, &request).await?;
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT w.workspace_id, w.slug, w.name FROM workspaces_index w
         JOIN workspace_members m ON m.workspace_id = w.workspace_id
         WHERE m.account_id = $1 AND w.deleting_at IS NULL AND ($2::uuid IS NULL OR w.workspace_id = $2)
         ORDER BY w.name",
    )
    .bind(a.account_id)
    .bind(a.workspace_lock)
    .fetch_all(&st.pg)
    .await?;
    Ok(Json(ConsentRequest {
        client_name: p.client.name.clone(),
        domain: p.domain.clone(),
        document_host: p.document_host.clone(),
        verified: authorize::verified(&p.client),
        kind: authorize::kind_of(&p.client).as_str().into(),
        scopes: scope_words(p.scopes),
        workspaces: rows
            .into_iter()
            .map(|(id, slug, name)| ConsentWorkspace { id, slug, name })
            .collect(),
    }))
}

/// Connect the app to one workspace: the browser then goes back to it with a code.
#[utoipa::path(post, path = "/oauth/requests/{request}/approve", operation_id = "approveConsentRequest",
    params(("request" = String, Path)), request_body = ConsentAnswer,
    responses((status = 200, body = ConsentDone), (status = 403, body = ErrorBody),
              (status = 404, body = ErrorBody)))]
async fn approve_request(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(request): Path<String>,
    Json(b): Json<ConsentAnswer>,
) -> ApiResult<Json<ConsentDone>> {
    let scopes = match b.scopes {
        Some(words) => Some(oauth::asked_scopes(Some(&words.join(" "))).map_err(ApiError::bad)?),
        None => None,
    };
    let redirect_to = authorize::approve(&st, &a, &request, b.workspace_id, scopes).await?;
    Ok(Json(ConsentDone { redirect_to }))
}

/// Refuse the app: the browser goes back to it with the refusal.
#[utoipa::path(post, path = "/oauth/requests/{request}/deny", operation_id = "denyConsentRequest",
    params(("request" = String, Path)),
    responses((status = 200, body = ConsentDone), (status = 404, body = ErrorBody)))]
async fn deny_request(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(request): Path<String>,
) -> ApiResult<Json<ConsentDone>> {
    let redirect_to = authorize::deny(&st, &a, &request).await?;
    Ok(Json(ConsentDone { redirect_to }))
}

/// The apps you connected, in every workspace, newest first.
#[utoipa::path(get, path = "/connected-apps", operation_id = "listConnectedApps",
    responses((status = 200, body = Vec<grants::ConnectedApp>), (status = 401, body = ErrorBody)))]
async fn list_connected_apps(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<Vec<grants::ConnectedApp>>> {
    Ok(Json(
        grants::list(&st, a.account_id, a.workspace_lock).await?,
    ))
}

/// The latest changes one of your connected apps made, newest first.
#[utoipa::path(get, path = "/connected-apps/{app}/changes", operation_id = "listConnectedAppChanges",
    params(("app" = Uuid, Path)),
    responses((status = 200, body = Vec<grants::AppChange>), (status = 404, body = ErrorBody)))]
async fn connected_app_changes(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(app): Path<Uuid>,
) -> ApiResult<Json<Vec<grants::AppChange>>> {
    grants::changes(&st, a.account_id, app)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::not_found("no such app"))
}

/// Disconnect an app: its tokens and webhook subscriptions end at once.
#[utoipa::path(delete, path = "/connected-apps/{app}", operation_id = "revokeConnectedApp",
    params(("app" = Uuid, Path)),
    responses((status = 200, body = Done), (status = 404, body = ErrorBody)))]
async fn revoke_connected_app(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(app): Path<Uuid>,
) -> ApiResult<Json<Done>> {
    if !oauth::revoke_grant(&st, a.account_id, app).await? {
        return Err(ApiError::not_found("no such app"));
    }
    Ok(Json(Done { done: true }))
}
