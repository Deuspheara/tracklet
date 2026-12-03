//! Setting the integration up (owners and admins signed in as themselves): connect, which shows
//! the secret once; a new secret; per team rules; disconnect.
//!
//! Owns: `GET|POST|DELETE /workspaces/{id}/github`, `POST .../github/secret`,
//! `PUT .../github/teams/{team}`. Tables: `github_integrations`, `github_team_rules`.
//! Not allowed: returning a secret anywhere but in the answer that created it.
use super::{plan::Rule, secret};
use crate::{admin::require_admin, config::Config, error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use model::*;
use serde_json::{Value as J, json};
use sync_server::Store;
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

fn not_connected() -> ApiError {
    ApiError::not_found("GitHub is not connected")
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

/// Every team of the workspace with its statuses.
async fn teams(st: &AppState, ws: Uuid) -> ApiResult<Vec<(Row, Vec<Row>)>> {
    let ids = sqlx::query_scalar!(
        "SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'",
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    let mut out = vec![];
    for id in ids {
        let Some(team) = st.store.get(ws, ModelKind::Team, id).await? else {
            continue;
        };
        let mut states = st
            .store
            .by_index(ws, ModelKind::WorkflowState, "team_id", id)
            .await?;
        states.sort_by_key(|s| (s.int("kind"), s.str("position").to_string()));
        out.push((team, states));
    }
    out.sort_by_key(|(t, _)| t.str("name").to_lowercase());
    Ok(out)
}

/// Every team with its statuses and its rule.
pub(super) async fn teams_with_rules(st: &AppState, ws: Uuid) -> ApiResult<Vec<J>> {
    let rules = sqlx::query!(
        "SELECT team_id, enabled, on_start, on_review, on_merge FROM github_team_rules
         WHERE workspace_id = $1",
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    Ok(teams(st, ws)
        .await?
        .iter()
        .map(|(team, states)| {
            let rule = rules.iter().find(|r| r.team_id == team.id);
            json!({
                "id": team.id,
                "name": team.str("name"),
                "key": team.str("key"),
                "enabled": rule.is_some_and(|r| r.enabled),
                "on_start": rule.and_then(|r| r.on_start),
                "on_review": rule.and_then(|r| r.on_review),
                "on_merge": rule.and_then(|r| r.on_merge),
                "states": states.iter().map(|s| json!({
                    "id": s.id, "name": s.str("name"), "kind": s.int("kind"),
                })).collect::<Vec<_>>(),
            })
        })
        .collect())
}

/// Whether the workspace has a way in from GitHub: the webhook, or a connection of the app.
/// The connectors whose links move issues by these rules: GitHub's and GitLab's (ADR 0031).
fn code_link_providers(st: &AppState) -> Vec<String> {
    st.integrations
        .connectors
        .iter()
        .filter(|(_, e)| e.applier == crate::integrations::Applier::CodeLinks)
        .map(|(id, _)| id.clone())
        .collect()
}

/// Whether the workspace has anything these rules serve: the webhook, or a code connection.
async fn reachable(st: &AppState, ws: Uuid) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM github_integrations WHERE workspace_id = $1)
               OR EXISTS(SELECT 1 FROM connections
                         WHERE workspace_id = $1 AND provider = ANY($2)) AS "yes!""#,
        ws,
        &code_link_providers(st)
    )
    .fetch_one(&st.pg)
    .await?)
}

/// `GET`: the connection, the latest deliveries and every team's rule. Never the secret.
async fn status(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let found = sqlx::query!(
        r#"SELECT hook_id,
                  (extract(epoch FROM last_delivery_at) * 1000)::bigint AS "delivered_at?",
                  last_delivery,
                  (extract(epoch FROM rejected_at) * 1000)::bigint AS "rejected_at?"
           FROM github_integrations WHERE workspace_id = $1"#,
        ws
    )
    .fetch_optional(&st.pg)
    .await?;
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
    let made = sqlx::query!(
        "INSERT INTO github_integrations (workspace_id, hook_id, secret_salt, created_by)
         VALUES ($1, $2, $3, $4) ON CONFLICT (workspace_id) DO NOTHING",
        ws,
        hook,
        salt,
        a.account_id
    )
    .execute(&st.pg)
    .await?;
    if made.rows_affected() == 0 {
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
    let hook = sqlx::query_scalar!(
        "UPDATE github_integrations SET secret_salt = $2, rotated_at = now(), rejected_at = NULL
         WHERE workspace_id = $1 RETURNING hook_id",
        ws,
        salt
    )
    .fetch_optional(&st.pg)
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
    let gone = sqlx::query!(
        "DELETE FROM github_integrations WHERE workspace_id = $1",
        ws
    )
    .execute(&st.pg)
    .await?;
    if gone.rows_affected() == 0 {
        return Err(not_connected());
    }
    // The rules stay while a connection of the app uses them.
    sqlx::query!(
        "DELETE FROM github_team_rules WHERE workspace_id = $1 AND NOT EXISTS(
             SELECT 1 FROM connections WHERE workspace_id = $1 AND provider = $2)",
        ws,
        connectors::Provider::Github.name()
    )
    .execute(&st.pg)
    .await?;
    tracing::info!(%ws, account = %a.account_id, "GitHub disconnected");
    Ok(Json(json!({ "disconnected": true })))
}

/// The rule a team starts with: In Progress, a review status when it has one, and Done.
fn default_rule(states: &[Row]) -> Rule {
    let first = |kind| states.iter().find(|s| s.int("kind") == kind).map(|s| s.id);
    let started = first(STATE_STARTED);
    let review = states
        .iter()
        .find(|s| s.int("kind") == STATE_STARTED && s.str("name").to_lowercase().contains("review"))
        .map(|s| s.id);
    Rule {
        on_start: started,
        on_review: review.or(started),
        on_merge: first(STATE_DONE),
    }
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
    if st.store.get(ws, ModelKind::Team, team).await?.is_none() {
        return Err(ApiError::not_found("team not found"));
    }
    let mut states = st
        .store
        .by_index(ws, ModelKind::WorkflowState, "team_id", team)
        .await?;
    states.sort_by_key(|s| (s.int("kind"), s.str("position").to_string()));
    if !reachable(&st, ws).await? {
        return Err(not_connected());
    }
    let old = sqlx::query!(
        "SELECT enabled, on_start, on_review, on_merge FROM github_team_rules
         WHERE workspace_id = $1 AND team_id = $2",
        ws,
        team
    )
    .fetch_optional(&st.pg)
    .await?;
    let newly = enabled && !old.as_ref().is_some_and(|r| r.enabled);
    let base = old.map_or_else(
        || default_rule(&states),
        |r| Rule {
            on_start: r.on_start,
            on_review: r.on_review,
            on_merge: r.on_merge,
        },
    );
    let pick = |name: &str, kept: Option<Uuid>| -> ApiResult<Option<Uuid>> {
        let Some(sent) = body.get(name) else {
            return Ok(kept);
        };
        if sent.is_null() {
            return Ok(None);
        }
        let id = sent.as_str().and_then(|s| s.parse::<Uuid>().ok());
        let state = states.iter().find(|s| Some(s.id) == id);
        match state {
            Some(s) if s.int("kind") != STATE_CANCELED => Ok(Some(s.id)),
            _ => Err(ApiError::bad(format!(
                "`{name}` is not a status this team can be moved to"
            ))),
        }
    };
    let rule = Rule {
        on_start: pick("on_start", base.on_start)?,
        on_review: pick("on_review", base.on_review)?,
        on_merge: pick("on_merge", base.on_merge)?,
    };
    sqlx::query!(
        "INSERT INTO github_team_rules
             (workspace_id, team_id, enabled, on_start, on_review, on_merge)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (workspace_id, team_id) DO UPDATE
             SET enabled = $3, on_start = $4, on_review = $5, on_merge = $6",
        ws,
        team,
        enabled,
        rule.on_start,
        rule.on_review,
        rule.on_merge
    )
    .execute(&st.pg)
    .await?;
    if newly {
        // Code connections look again at what is open: the team's issues were passed by.
        for provider in code_link_providers(&st) {
            crate::integrations::sync::read_again(&st, ws, &provider).await?;
        }
    }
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
