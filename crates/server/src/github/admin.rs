//! Setting the integration up (owners and admins signed in as themselves): connect, which shows
//! the secret once; a new secret; per team rules; disconnect.
//!
//! Owns: `GET|POST|DELETE /workspaces/{id}/github`, `POST .../github/secret`,
//! `PUT .../github/teams/{team}`. Tables: `github_integrations`, `github_team_rules`.
//! Not allowed: returning a secret anywhere but in the answer that created it.
use super::{
    not_connected,
    rules::{self, teams_with_rules},
    secret, store,
};
use crate::{admin::require_admin, config::Config, error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use serde_json::{Value as J, json};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/workspaces/{id}/github",
            get(status).post(connect).delete(disconnect),
        )
        .route("/workspaces/{id}/github/secret", post(rotate))
        .route("/workspaces/{id}/github/teams/{team}", put(set_team))
}

/// A person who administers the workspace: tokens made for scripts and agents may not.
async fn allow(st: &AppState, a: &Authed, ws: Uuid, write: bool) -> ApiResult<()> {
    require_admin(st, a, ws, write).await?;
    if a.is_api_token() {
        return Err(ApiError::forbidden(
            "sign in to manage the GitHub integration",
        ));
    }
    Ok(())
}

fn server_key(cfg: &Config) -> ApiResult<&str> {
    cfg.secret_key.as_deref().ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "the server has no SECRET_KEY (at least 32 random characters)".into(),
        )
    })
}

/// Where GitHub should deliver to.
fn webhook_url(cfg: &Config, hook: Uuid) -> String {
    let base = cfg.webhook_public_url.as_deref().unwrap_or(&cfg.public_url);
    format!("{base}/webhooks/github/{hook}")
}

/// Whether an address cannot possibly be reached from the internet.
fn is_local(address: &str) -> bool {
    let Some(host) = url::Url::parse(address)
        .ok()
        .and_then(|u| u.host().map(|h| h.to_owned()))
    else {
        return true;
    };
    match host {
        url::Host::Ipv4(ip) => {
            ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
        }
        url::Host::Ipv6(ip) => ip.is_loopback() || ip.is_unspecified(),
        url::Host::Domain(d) => {
            !d.contains('.') || d.ends_with(".local") || d.ends_with(".localhost")
        }
    }
}

/// `GET`: the connection, the latest deliveries and every team's rule. Never the secret.
async fn status(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let found = store::integration(&st.pg, ws).await?;
    let teams = if found.is_some() {
        teams_with_rules(&st, ws).await?
    } else {
        vec![]
    };
    let url = found.as_ref().map(|f| webhook_url(&st.cfg, f.hook_id));
    Ok(Json(json!({
        "configured": st.cfg.secret_key.is_some(),
        "connected": found.is_some(),
        "local_only": url.as_deref().is_some_and(is_local),
        "webhook_url": url,
        "last_delivery_at": found.as_ref().and_then(|f| f.delivered_at),
        "last_delivery": found.as_ref().and_then(|f| f.last_delivery.clone()),
        "rejected_at": found.as_ref().and_then(|f| f.rejected_at),
        "teams": teams,
    })))
}

/// `POST`: create the webhook. The answer is the only place its secret ever appears.
async fn connect(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let key = server_key(&st.cfg)?;
    let (hook, salt) = (Uuid::new_v4(), secret::new_salt());
    if !store::create(&st.pg, ws, hook, &salt, a.account_id).await? {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "GitHub is already connected".into(),
        ));
    }
    tracing::info!(%ws, account = %a.account_id, "GitHub webhook created");
    Ok(Json(json!({
        "webhook_url": webhook_url(&st.cfg, hook),
        "secret": secret::webhook_secret(key, ws, hook, &salt),
    })))
}

/// `POST .../secret`: a new secret; deliveries signed with the old one are refused from now on.
async fn rotate(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let key = server_key(&st.cfg)?;
    let salt = secret::new_salt();
    let hook = store::resalt(&st.pg, ws, &salt)
        .await?
        .ok_or_else(not_connected)?;
    tracing::info!(%ws, account = %a.account_id, "GitHub webhook secret replaced");
    Ok(Json(json!({
        "webhook_url": webhook_url(&st.cfg, hook),
        "secret": secret::webhook_secret(key, ws, hook, &salt),
    })))
}

/// `DELETE`: the webhook stops existing, with its rules. Links already on issues stay.
async fn disconnect(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    if !store::delete(&st.pg, ws).await? {
        return Err(not_connected());
    }
    // The rules stay while a connection of the app uses them.
    store::delete_unused_rules(&st.pg, ws, connectors::Provider::Github.name()).await?;
    tracing::info!(%ws, account = %a.account_id, "GitHub disconnected");
    Ok(Json(json!({ "disconnected": true })))
}

/// `PUT .../teams/{team}` with `enabled` and, optionally, the statuses (`null`: do not move).
/// A field left out keeps its value; a team set up for the first time gets the defaults.
async fn set_team(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
    Json(body): Json<J>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let enabled = body["enabled"]
        .as_bool()
        .ok_or_else(|| ApiError::bad("`enabled` is required"))?;
    let rule = rules::change(&st, ws, team, enabled, &body).await?;
    Ok(Json(json!({
        "id": team, "enabled": enabled,
        "on_start": rule.on_start, "on_review": rule.on_review, "on_merge": rule.on_merge,
    })))
}

#[cfg(test)]
mod tests {
    use super::is_local;

    #[test]
    fn addresses_github_cannot_reach_are_flagged() {
        for local in [
            "http://localhost:8080/x",
            "http://127.0.0.1:8090/x",
            "http://[::1]:8090/x",
            "https://192.168.1.4/x",
            "https://tracklet.local/x",
            "http://server:8080/x",
        ] {
            assert!(is_local(local), "{local}");
        }
        for public in ["https://tracklet.example.com/x", "https://203.0.113.9/x"] {
            assert!(!is_local(public), "{public}");
        }
    }
}
