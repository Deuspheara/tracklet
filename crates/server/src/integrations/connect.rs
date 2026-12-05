//! The settings of a workspace's connections (owners and admins signed in as themselves) and the
//! connect flow: the person is sent to the provider with a value that works once, and what the
//! browser brings back is checked with the provider before anything is kept. Any registered
//! connector, named in the address; `github` keeps the addresses and answers it always had.
//!
//! Connectors that sign in with OAuth hand over tokens: they go to the vault in the transaction
//! that keeps the connection (ADR 0031), and each flow has its own PKCE verifier, kept with its
//! state.
//!
//! A connector may also take a token a person made at the provider (GitLab's read-only personal
//! access token, when no GitLab application may be registered): `POST .../token` checks it with
//! the provider and keeps it in the vault the same way, with no flow and no browser.
//!
//! Owns: `GET /workspaces/{id}/integrations/{provider}`, `POST .../connect`, `POST .../token`,
//! `POST .../{connection}/sync`, `DELETE .../{connection}`,
//! `GET /api/web/integrations/{provider}/callback`, `release`, `connect_with_token`. Tables: `connections`,
//! `connect_states`, `connector_tokens` (through `vault`).
//! Not allowed: keeping anything the browser claims, or a token anywhere but the vault.
use super::contract::sync;
use super::outbox::enqueue_sync;
use super::schedule::{Facts, Health};
use super::{Applier, Entry};
use crate::web::WebAuth;
use crate::{admin::require_admin, error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, post},
};
use connectors::{Connect, ConnectReturn, ConnectionRef, ConnectorError, Provider, Returned};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

/// A connect flow must come back within this long.
const STATE_MINUTES: i32 = 10;
/// Work this old still waiting for Temporal shows as delayed.
const DELAYED_AFTER_SECS: i64 = 60;

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces/{id}/integrations/{provider}", get(status))
        .route(
            "/workspaces/{id}/integrations/{provider}/connect",
            post(begin),
        )
        .route(
            "/workspaces/{id}/integrations/{provider}/token",
            post(with_token),
        )
        .route(
            "/workspaces/{id}/integrations/{provider}/{connection}/sync",
            post(sync_now),
        )
        .route(
            "/workspaces/{id}/integrations/{provider}/{connection}",
            delete(disconnect),
        )
}

pub fn browser_routes() -> Router<AppState> {
    Router::new().route("/api/web/integrations/{provider}/callback", get(callback))
}

/// A person who administers the workspace: tokens made for scripts and agents may not.
pub async fn allow(st: &AppState, a: &Authed, ws: Uuid, write: bool) -> ApiResult<()> {
    require_admin(st, a, ws, write).await?;
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to manage connections"));
    }
    Ok(())
}

/// How the connector signs in here, or why it cannot.
fn connecting(entry: &Entry) -> ApiResult<Arc<dyn Connect>> {
    entry.connector.connect.clone().ok_or_else(|| {
        let name = entry.connector.description().name;
        let why = if entry.connector.id() == Provider::Github.name() {
            "this server has no GitHub App (see deploy/README.md)".to_string()
        } else {
            format!("this server has no settings for {name}")
        };
        ApiError(StatusCode::CONFLICT, why)
    })
}

/// How many of a connection's latest skipped items its page shows.
const SKIPPED_SHOWN: i64 = 20;

/// `[{what, problem, at}]`, without the row ids that only kept the order stable.
fn skipped(rows: &J) -> J {
    let list = rows.as_array().map(Vec::as_slice).unwrap_or_default();
    J::Array(
        list.iter()
            .map(|r| json!({"what": r["what"], "problem": r["problem"], "at": r["at"]}))
            .collect(),
    )
}

async fn status(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider)): Path<(Uuid, String)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let entry = st.integrations.find(&provider)?;
    let rows = sqlx::query!(
        r#"SELECT id, account, problem,
                  revoked_at IS NOT NULL AS "revoked!",
                  (extract(epoch FROM now()) * 1000)::bigint AS "now!",
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM signed_at) * 1000)::bigint AS "signed?",
                  (extract(epoch FROM unannounced_at) * 1000)::bigint AS "unannounced?",
                  (extract(epoch FROM degraded_at) * 1000)::bigint AS "degraded?",
                  (extract(epoch FROM changed_at) * 1000)::bigint AS "changed?",
                  (extract(epoch FROM synced_at) * 1000)::bigint AS "synced?",
                  (extract(epoch FROM next_sync_at) * 1000)::bigint AS "next?",
                  EXISTS (SELECT 1 FROM connector_tokens t WHERE t.connection_id = c.id) AS "tokens!",
                  ARRAY(SELECT stream FROM connection_streams s
                        WHERE s.connection_id = c.id ORDER BY stream) AS "repositories!",
                  (SELECT coalesce(jsonb_agg(d ORDER BY d.at DESC, d.id DESC), '[]'::jsonb)
                   FROM (SELECT l.id, l.what, l.problem,
                                (extract(epoch FROM l.created_at) * 1000)::bigint AS at
                         FROM sync_dead_letters l WHERE l.connection_id = c.id
                         ORDER BY l.created_at DESC, l.id DESC
                         LIMIT $3) d) AS "skipped!"
           FROM connections c
           WHERE workspace_id = $1 AND provider = $2
           ORDER BY created_at"#,
        ws,
        provider,
        SKIPPED_SHOWN
    )
    .fetch_all(&st.pg)
    .await?;
    let delayed = sqlx::query_scalar!(
        r#"SELECT (extract(epoch FROM min(o.created_at)) * 1000)::bigint AS "since?"
           FROM workflow_outbox o
           WHERE o.workflow_id IN (SELECT 'sync/' || id FROM connections
                                   WHERE workspace_id = $1 AND provider = $3)
             AND o.created_at < now() - make_interval(secs => $2)"#,
        ws,
        DELAYED_AFTER_SECS as f64,
        provider
    )
    .fetch_one(&st.pg)
    .await?;
    let connections: Vec<J> = rows
        .iter()
        .map(|c| {
            let facts = Facts {
                now: c.now,
                signed: c.signed,
                unannounced: c.unannounced,
                degraded: c.degraded,
                changed: c.changed,
                // Health does not depend on it.
                polled: false,
            };
            let health = match facts.health(&st.cfg.sync_times) {
                Health::Healthy => "healthy",
                Health::Unproven => "unproven",
                Health::Failing => "failing",
            };
            json!({
                "id": c.id,
                "account": c.account,
                "created_at": c.created,
                "revoked": c.revoked,
                "health": health,
                "synced_at": c.synced,
                "next_sync_at": c.next,
                "changed_at": c.changed,
                "problem": c.problem,
                "repositories": c.repositories,
                "tokens": c.tokens,
                // What it could not apply (a delivery, a change, an alert), newest first.
                "skipped": skipped(&c.skipped),
            })
        })
        .collect();
    let teams = if connections.is_empty() || entry.applier != Applier::CodeLinks {
        vec![]
    } else {
        crate::github::teams_with_rules(&st, ws).await?
    };
    let described = entry.connector.description();
    let choices = if described.resources.as_ref().is_some_and(|r| r.per_team) {
        super::resources::choices(&st, ws, &provider).await?
    } else {
        vec![]
    };
    Ok(Json(json!({
        "configured": entry.connector.configured(),
        // Signs in at the provider (`POST .../connect`) and/or takes a token (`POST .../token`).
        "sign_in": entry.connector.connect.is_some(),
        "token": entry.connector.token.is_some(),
        "background": st.integrations.temporal.is_some(),
        "connections": connections,
        "delayed_since": delayed,
        "teams": teams,
        "connector": described,
        "choices": choices,
        "resources": super::resources::known(&st, ws, &provider).await?,
        "labels": super::resources::labels(&st, ws, &provider).await?,
    })))
}

/// Where to send the person, with the value that must come back.
async fn begin(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider)): Path<(Uuid, String)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let entry = st.integrations.find(&provider)?;
    let connect = connecting(entry)?;
    let state = new_token("ghc");
    // 32 random bytes, written as PKCE asks (43 characters).
    let verifier = new_token("v").split_off(2);
    sqlx::query!("DELETE FROM connect_states WHERE expires_at < now()")
        .execute(&st.pg)
        .await?;
    sqlx::query!(
        "INSERT INTO connect_states (state_hash, workspace_id, account_id, provider, expires_at, verifier)
         VALUES ($1, $2, $3, $5, now() + make_interval(mins => $4), $6)",
        hash_token(&state),
        ws,
        a.account_id,
        STATE_MINUTES,
        provider,
        verifier
    )
    .execute(&st.pg)
    .await?;
    let url = connect
        .begin_connect(&state, &verifier)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "url": url })))
}

/// Back to the connector's settings page of `slug`, saying how it went: its own page when it has
/// one (`/settings/github`), else the connection screen.
fn settings(st: &AppState, entry: &Entry, slug: &str, outcome: &str, say: &str) -> Response {
    let say: String = url::form_urlencoded::byte_serialize(say.as_bytes()).collect();
    let base = &st.cfg.public_url;
    let page = match entry.connector.description().page {
        Some(page) => page.to_string(),
        None => format!("connections/{}", entry.connector.id()),
    };
    Redirect::to(&format!(
        "{base}/app/{slug}/settings/{page}?{outcome}={say}"
    ))
    .into_response()
}

/// The provider sends the browser here after the person agreed.
async fn callback(
    State(st): State<AppState>,
    Path(provider): Path<String>,
    session: ApiResult<WebAuth>,
    Query(query): Query<BTreeMap<String, String>>,
) -> ApiResult<Response> {
    let entry = st.integrations.find(&provider)?;
    let WebAuth(a) = session.map_err(|_| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            "sign in to Tracklet in this browser, then connect again from Settings".into(),
        )
    })?;
    let connect = connecting(entry)?;
    let state = query.get("state").map(String::as_str).unwrap_or_default();
    // The value works once, for the person it was made for, for a few minutes, and only comes
    // back through the connector it was made for.
    let began = sqlx::query!(
        "DELETE FROM connect_states
         WHERE state_hash = $1 AND account_id = $2 AND provider = $3 AND expires_at > now()
         RETURNING workspace_id, verifier",
        hash_token(state),
        a.account_id,
        provider
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| ApiError::bad("this link has expired or was used: connect again"))?;
    let ws = began.workspace_id;
    // Rights are read again: they may have changed since the flow began.
    allow(&st, &a, ws, true).await?;
    let slug = sqlx::query_scalar!(
        "SELECT slug FROM workspaces_index WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| ApiError::not_found("no such workspace"))?;
    let returned = match connect.read_return(&query) {
        Returned::Back(back) => ConnectReturn {
            verifier: began.verifier.unwrap_or_default(),
            ..back
        },
        Returned::Waiting(say) => return Ok(settings(&st, entry, &slug, "problem", &say)),
    };
    let name = entry.connector.description().name;
    let connected = match connect.finish_connect(&returned).await {
        Ok(connected) => connected,
        Err(e @ (ConnectorError::Refused(_) | ConnectorError::NotFound)) => {
            tracing::warn!(%ws, account = %a.account_id, %provider, error = %e, "connect refused");
            return Ok(settings(&st, entry, &slug, "problem", &e.to_string()));
        }
        Err(e) => {
            tracing::warn!(%ws, %provider, error = %e, "connect failed");
            let say = format!("{name} could not be asked: try again in a moment");
            return Ok(settings(&st, entry, &slug, "problem", &say));
        }
    };
    // A connector answers only for itself.
    if connected.connection.provider.name() != provider {
        return Err(ApiError::internal("a connector answered for another"));
    }
    // Tokens are kept only with the vault's keys; a connector that hands some over needs them.
    let vault = match (&connected.tokens, &st.cfg.vault_keys) {
        (Some(_), None) => {
            if let Some(t) = &connected.tokens {
                let _ = connect.release_tokens(t).await;
            }
            let say = "this server has no token vault (TOKEN_VAULT_KEYS_FILE)";
            return Ok(settings(&st, entry, &slug, "problem", say));
        }
        (_, keys) => keys.clone(),
    };
    // One Slack workspace (or Microsoft tenant) per Tracklet workspace: channels and people are
    // kept per connection, and a second would leave half of them to the wrong token (ADR 0032,
    // ADR 0035).
    if provider == Provider::Slack.name() || provider == Provider::Teams.name() {
        let other: Option<String> = sqlx::query_scalar(
            "SELECT external_id FROM connections
             WHERE workspace_id = $1 AND provider = $2 AND external_id <> $3 LIMIT 1",
        )
        .bind(ws)
        .bind(&provider)
        .bind(&connected.connection.external_id)
        .fetch_optional(&st.pg)
        .await?;
        if other.is_some() {
            let say = if provider == Provider::Teams.name() {
                "another Microsoft organisation is connected: disconnect it first"
            } else {
                "another Slack workspace is connected: disconnect it first"
            };
            return Ok(settings(&st, entry, &slug, "problem", say));
        }
    }
    let personal = entry.connector.description().personal_grant;
    let mut tx = st.pg.begin().await?;
    // A connector that keeps a person's tokens starts a revoked connection afresh, under a new
    // id: hooks made for the old one never verify again (ADR 0031). An installation's connection
    // (Slack, Sentry) keeps its id, so its channels, linked people and links stay (ADR 0032).
    if connected.tokens.is_some() && personal {
        let old = sqlx::query_scalar!(
            "DELETE FROM connections
             WHERE provider = $1 AND external_id = $2 AND workspace_id = $3
               AND revoked_at IS NOT NULL
             RETURNING id",
            provider,
            connected.connection.external_id,
            ws
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(old) = old {
            enqueue_sync(&mut tx, old, sync::STOP).await?;
        }
    }
    // An installation installed again (Sentry: uninstalled, then installed for the same
    // organisation) comes back under a new installation id. It is the same account: its
    // connection moves to the new installation and keeps its id, links and team choices,
    // instead of a second connection beside the revoked one (TRK-197). Sentry only: no other
    // connector is known to reuse an account under a new id.
    if let (true, false, Some(account)) = (
        provider == Provider::Sentry.name(),
        personal,
        &connected.connection.account,
    ) {
        sqlx::query!(
            "UPDATE connections SET external_id = $4
             WHERE id = (SELECT id FROM connections
                         WHERE workspace_id = $1 AND provider = $2 AND account = $3
                           AND external_id <> $4
                         ORDER BY revoked_at IS NULL DESC, created_at DESC LIMIT 1)
               AND NOT EXISTS (SELECT 1 FROM connections WHERE provider = $2 AND external_id = $4)",
            ws,
            provider,
            account,
            connected.connection.external_id
        )
        .execute(&mut *tx)
        .await?;
    }
    // Reconnecting makes the person who signed in the one the tokens belong to.
    let kept = sqlx::query_scalar!(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, $6, $3, $4, $5)
         ON CONFLICT (provider, external_id) DO UPDATE
             SET account = $4, revoked_at = NULL, problem = NULL, created_by = $5
             WHERE connections.workspace_id = $2
         RETURNING id",
        Uuid::now_v7(),
        ws,
        connected.connection.external_id,
        connected.account,
        a.account_id,
        provider
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = kept else {
        drop(tx);
        if let Some(t) = &connected.tokens {
            let _ = connect.release_tokens(t).await;
        }
        let say = "that account is connected to another workspace";
        return Ok(settings(&st, entry, &slug, "problem", say));
    };
    // What a reconnect replaces is given back once the new pair is kept.
    let mut replaced = None;
    if let (Some(tokens), Some(keys)) = (&connected.tokens, &vault) {
        // Under the tokens' lock: a refresh running now finishes first, and what it kept is
        // the pair replaced.
        crate::vault::lock(&mut tx, id).await?;
        replaced = crate::vault::held_in(&mut tx, keys, id, &provider).await?;
        crate::vault::store(&mut tx, keys, id, &provider, tokens)
            .await
            .map_err(ApiError::internal)?;
    }
    if entry.connector.sync.is_some() {
        enqueue_sync(&mut tx, id, sync::SYNC_NOW).await?;
    }
    tx.commit().await?;
    if let Some(old) = replaced {
        let _ = connect.release_tokens(&old).await;
    }
    let kept = ConnectionRef::new(
        connected.connection.provider.clone(),
        &connected.connection.external_id,
    )
    .local(id)
    .account(connected.account.clone());
    if let Err(e) = connect.confirm(&kept).await {
        tracing::warn!(%ws, %provider, error = %e, "the provider was not told the connection is kept");
    }
    if provider == Provider::Sentry.name() {
        super::sentry::connected(&st, ws, id, a.account_id).await?;
    }
    tracing::info!(%ws, account = %a.account_id, connection = %id, %provider, "connected");
    Ok(settings(&st, entry, &slug, "connected", &connected.account))
}

#[derive(serde::Deserialize)]
struct TokenBody {
    token: String,
}

/// Connect with a token made at the provider: `{"token": "..."}`. Answers the connection's id
/// and the account the token acts as. The token is never answered or logged.
async fn with_token(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider)): Path<(Uuid, String)>,
    Json(body): Json<TokenBody>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let (id, account) = connect_with_token(&st, ws, &provider, a.account_id, &body.token).await?;
    Ok(Json(json!({ "connection": id, "account": account })))
}

/// Check `token` with `provider`, then keep the connection and the token (in the vault) for
/// workspace `ws`, made by `by`, and have it read at once. Nothing is written at the provider.
pub async fn connect_with_token(
    st: &AppState,
    ws: Uuid,
    provider: &str,
    by: Uuid,
    token: &str,
) -> ApiResult<(Uuid, String)> {
    let entry = st.integrations.find(provider)?;
    let name = entry.connector.description().name;
    let taker = entry.connector.token.clone().ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            format!("{name} does not connect with a token on this server"),
        )
    })?;
    let keys = st.cfg.vault_keys.clone().ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "this server has no token vault (TOKEN_VAULT_KEYS_FILE)".into(),
        )
    })?;
    let connected = match taker.connect_with_token(token).await {
        Ok(connected) => connected,
        Err(e @ (ConnectorError::Refused(_) | ConnectorError::NotFound)) => {
            tracing::warn!(%ws, %provider, error = %e, "token refused");
            return Err(ApiError::bad(e.to_string()));
        }
        Err(e) => {
            tracing::warn!(%ws, %provider, error = %e, "token not checked");
            return Err(ApiError(
                StatusCode::BAD_GATEWAY,
                format!("{name} could not be asked: try again in a moment"),
            ));
        }
    };
    if connected.connection.provider.name() != provider {
        return Err(ApiError::internal("a connector answered for another"));
    }
    let tokens = connected
        .tokens
        .as_ref()
        .ok_or_else(|| ApiError::internal("a token connection kept no token"))?;
    let mut tx = st.pg.begin().await?;
    // As for a sign-in: a revoked connection of the same account starts afresh.
    if entry.connector.description().personal_grant {
        let old = sqlx::query_scalar!(
            "DELETE FROM connections
             WHERE provider = $1 AND external_id = $2 AND workspace_id = $3
               AND revoked_at IS NOT NULL
             RETURNING id",
            provider,
            connected.connection.external_id,
            ws
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(old) = old {
            enqueue_sync(&mut tx, old, sync::STOP).await?;
        }
    }
    let kept = sqlx::query_scalar!(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, $6, $3, $4, $5)
         ON CONFLICT (provider, external_id) DO UPDATE
             SET account = $4, revoked_at = NULL, problem = NULL, created_by = $5
             WHERE connections.workspace_id = $2
         RETURNING id",
        Uuid::now_v7(),
        ws,
        connected.connection.external_id,
        connected.account,
        by,
        provider
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = kept else {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "that account is connected to another workspace".into(),
        ));
    };
    crate::vault::lock(&mut tx, id).await?;
    let replaced = crate::vault::held_in(&mut tx, &keys, id, provider).await?;
    crate::vault::store(&mut tx, &keys, id, provider, tokens)
        .await
        .map_err(ApiError::internal)?;
    if entry.connector.sync.is_some() {
        enqueue_sync(&mut tx, id, sync::SYNC_NOW).await?;
    }
    tx.commit().await?;
    // A signed-in pair this token replaces is given back, where the server can sign in.
    if let (Some(old), Some(connect)) = (replaced, &entry.connector.connect) {
        let _ = connect.release_tokens(&old).await;
    }
    tracing::info!(%ws, account = %by, connection = %id, %provider, "connected with a token");
    Ok((id, connected.account))
}

fn missing() -> ApiError {
    ApiError::not_found("no such connection")
}

async fn sync_now(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider, connection)): Path<(Uuid, String, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    st.integrations.find(&provider)?;
    let mut tx = st.pg.begin().await?;
    sqlx::query_scalar!(
        "SELECT id FROM connections WHERE id = $1 AND workspace_id = $2 AND provider = $3",
        connection,
        ws,
        provider
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(missing)?;
    enqueue_sync(&mut tx, connection, sync::SYNC_NOW).await?;
    tx.commit().await?;
    Ok(Json(json!({ "asked": true })))
}

/// Remove the app from the account and forget the connection. Links already on issues stay.
async fn disconnect(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider, connection)): Path<(Uuid, String, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let entry = st.integrations.find(&provider)?;
    let external_id = sqlx::query_scalar!(
        "SELECT external_id FROM connections WHERE id = $1 AND workspace_id = $2 AND provider = $3",
        connection,
        ws,
        provider
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(missing)?;
    // The provider is asked first: while it cannot be reached the connection stays, to be tried
    // again. Without its settings on this server there is nobody to ask.
    if let Some(connect) = &entry.connector.connect {
        let r = ConnectionRef::new(Provider::new(provider.clone()), external_id).local(connection);
        match connect.disconnect(&r).await {
            Ok(()) | Err(ConnectorError::Revoked | ConnectorError::NotFound) => {}
            Err(e) => {
                tracing::warn!(%ws, %provider, error = %e, "could not remove the app");
                let name = entry.connector.description().name;
                return Err(ApiError(
                    StatusCode::BAD_GATEWAY,
                    format!("{name} could not be asked to remove the app: try again"),
                ));
            }
        }
    }
    let mut tx = st.pg.begin().await?;
    enqueue_sync(&mut tx, connection, sync::STOP).await?;
    sqlx::query!("DELETE FROM connections WHERE id = $1", connection)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    tracing::info!(%ws, account = %a.account_id, %connection, %provider, "disconnected");
    Ok(Json(json!({ "disconnected": true })))
}

/// Let go of a connection whose person can no longer hold it (they left the workspace or were
/// erased), or that the provider refuses: its hooks removed and tokens revoked at the provider,
/// best effort, then its tokens erased and the connection marked revoked, saying `why`. All of it
/// under the tokens' lock, so that no refresh brings them back.
pub async fn release(st: &AppState, connection: Uuid, why: &str) -> sqlx::Result<()> {
    let found = sqlx::query!(
        "SELECT provider, external_id FROM connections WHERE id = $1",
        connection
    )
    .fetch_optional(&st.pg)
    .await?;
    let Some(found) = found else { return Ok(()) };
    let mut tx = st.pg.begin().await?;
    crate::vault::lock(&mut tx, connection).await?;
    let connect = st
        .integrations
        .get(&found.provider)
        .and_then(|e| e.connector.connect.clone());
    if let Some(connect) = connect {
        let r = ConnectionRef::new(Provider::new(found.provider.clone()), found.external_id)
            .local(connection);
        if let Err(e) = connect.disconnect(&r).await {
            tracing::warn!(%connection, error = %e, "the provider could not be told");
        }
    }
    crate::vault::revoke_in(&mut tx, connection, why).await?;
    enqueue_sync(&mut tx, connection, sync::SYNC_NOW).await?;
    tx.commit().await?;
    tracing::info!(%connection, provider = %found.provider, why, "connection released");
    Ok(())
}
