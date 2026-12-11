//! `POST /webhooks/connectors/{provider}`: a connector's one webhook (`/webhooks/github-app` is
//! GitHub's, as it always was). In order: rate limit per address, content type and size, a bounded
//! read, the signature over the exact bytes, then the delivery is stored with the signal that has
//! it applied, and answered at once. Connectors whose senders many customers share (GitLab) are
//! limited per verified connection instead, and a delivery for a connection nobody has, or one
//! revoked, is answered `410 Gone` so that the provider turns the hook off.
//!
//! Owns: the routes. Tables: `connector_events`, `connections` (what deliveries say of them).
//! Not allowed: applying anything here, or answering with anything about a workspace.
use super::contract::sync;
use super::outbox::enqueue_sync;
use crate::{error::*, state::*, throttle::ClientIp};
use axum::extract::Path;
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::post,
};
use connectors::{ConnectorError, Meaning, Provider};
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use std::time::Duration;

const READ_TIMEOUT: Duration = Duration::from_secs(8);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks/github-app", post(github_app))
        .route("/webhooks/connectors/{provider}", post(by_connector))
}

async fn github_app(
    st: State<AppState>,
    address: ClientIp,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<(StatusCode, Json<J>)> {
    receive(st, Provider::Github.name(), address, headers, body).await
}

async fn by_connector(
    st: State<AppState>,
    Path(provider): Path<String>,
    address: ClientIp,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<(StatusCode, Json<J>)> {
    receive(st, &provider, address, headers, body).await
}

fn refuse(status: StatusCode, why: &str) -> ApiError {
    ApiError(status, why.into())
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

async fn holds_tokens(st: &AppState, connection: uuid::Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM connector_tokens WHERE connection_id = $1)")
        .bind(connection)
        .fetch_one(&st.pg)
        .await
}

async fn receive(
    State(st): State<AppState>,
    provider: &str,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<(StatusCode, Json<J>)> {
    let Some(hook) = st
        .integrations
        .get(provider)
        .and_then(|e| e.connector.webhook.clone())
    else {
        return Err(ApiError::not_found("no such webhook"));
    };
    let shared = hook.shared_senders();
    if !st.webhooks.allow_address(&address, shared) {
        return Err(refuse(StatusCode::TOO_MANY_REQUESTS, "too many deliveries"));
    }
    let json_body = text(&headers, header::CONTENT_TYPE.as_str())
        .is_some_and(|t| t.split(';').next() == Some("application/json"));
    if !json_body {
        return Err(refuse(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "set the webhook's content type to application/json",
        ));
    }
    let signature = text(&headers, hook.signature_header())
        .ok_or_else(|| refuse(StatusCode::UNAUTHORIZED, "the delivery is not signed"))?;
    // What the headers alone prove is checked before a slot is taken and the body read.
    let header = |name: &str| text(&headers, name).map(str::to_string);
    if let Err(e) = hook.precheck(&header) {
        return Err(refuse(StatusCode::UNAUTHORIZED, &e.to_string()));
    }
    let large = || refuse(StatusCode::PAYLOAD_TOO_LARGE, "the delivery is too large");
    let max = crate::github::MAX_BODY;
    let declared =
        text(&headers, header::CONTENT_LENGTH.as_str()).and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|l| l > max) {
        return Err(large());
    }
    let mut slot = st
        .webhooks
        .slot((!shared).then_some(address.as_str()))
        .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "busy, deliver again"))?;
    let bytes = tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, max))
        .await
        .map_err(|_| {
            refuse(
                StatusCode::REQUEST_TIMEOUT,
                "the delivery arrived too slowly",
            )
        })?
        .map_err(|_| large())?;
    let _ = signature;
    let event = match hook.verify_delivery(&header, &bytes) {
        Ok(event) => event,
        Err(ConnectorError::Refused(why)) => {
            // A wrong secret, or a stranger: nothing in the body can be believed, so the
            // operator hears of it, and no connection is blamed.
            super::alerts::note(&st.pg, super::alerts::BAD_SIGNATURE).await?;
            return Err(refuse(StatusCode::UNAUTHORIZED, &why));
        }
        Err(e) => return Err(ApiError::bad(e.to_string())),
    };
    slot.proven();
    let ignored = |why: &str| Ok((StatusCode::ACCEPTED, Json(json!({ "ignored": why }))));
    let gone = || {
        Ok((
            StatusCode::GONE,
            Json(json!({ "ignored": "no such connection" })),
        ))
    };
    let found = match (&event.local_id, &event.external_id) {
        // The delivery's secret names Tracklet's connection: only a live one of this connector.
        (Some(local), _) => {
            let Ok(id) = uuid::Uuid::parse_str(local) else {
                return gone();
            };
            sqlx::query_scalar!(
                "SELECT id FROM connections WHERE id = $1 AND provider = $2 AND revoked_at IS NULL",
                id,
                provider
            )
            .fetch_optional(&st.pg)
            .await?
        }
        (None, Some(external_id)) => {
            sqlx::query_scalar!(
                "SELECT id FROM connections WHERE provider = $1 AND external_id = $2",
                provider,
                external_id
            )
            .fetch_optional(&st.pg)
            .await?
        }
        (None, None) => return ignored("it names no installation"),
    };
    let Some(connection) = found else {
        if shared {
            return gone();
        }
        return ignored("no workspace is connected to that installation");
    };
    if shared && !st.webhooks.allow_hook(connection.as_bytes()) {
        return Err(refuse(StatusCode::TOO_MANY_REQUESTS, "too many deliveries"));
    }
    let mut tx = st.pg.begin().await?;
    sqlx::query!(
        "UPDATE connections SET signed_at = now() WHERE id = $1",
        connection
    )
    .execute(&mut *tx)
    .await?;
    match hook.meaning(&event) {
        Meaning::Revoke if holds_tokens(&st, connection).await? => {
            // Tokens the provider withdrew are erased with the connection's release
            // (Sentry's `installation.deleted`; ADR 0032).
            tx.commit().await?;
            let why = "the provider removed the connection: connect again";
            super::connect::release(&st, connection, why).await?;
            return Ok((StatusCode::ACCEPTED, Json(json!({ "accepted": true }))));
        }
        meaning @ (Meaning::Revoke | Meaning::Restore) => {
            let revoked = meaning == Meaning::Revoke;
            sqlx::query!(
                "UPDATE connections SET revoked_at = CASE WHEN $2 THEN now() END WHERE id = $1",
                connection,
                revoked
            )
            .execute(&mut *tx)
            .await?;
            // The workflow looks and finds the connection revoked, or back.
            enqueue_sync(&mut tx, connection, sync::SYNC_NOW).await?;
        }
        Meaning::Store => {
            // The signature covers only the body, so that is what identifies a delivery.
            let hash = Sha256::digest(&bytes).to_vec();
            let stored = sqlx::query!(
                "INSERT INTO connector_events (connection_id, body_hash, kind, body)
                 VALUES ($1, $2, $3, $4) ON CONFLICT (connection_id, body_hash) DO NOTHING",
                connection,
                hash,
                event.kind,
                bytes.as_ref()
            )
            .execute(&mut *tx)
            .await?;
            if stored.rows_affected() == 0 {
                tx.commit().await?;
                return Ok((StatusCode::ACCEPTED, Json(json!({ "duplicate": true }))));
            }
            enqueue_sync(&mut tx, connection, sync::EVENT).await?;
        }
        Meaning::Ignore => {
            tx.commit().await?;
            return ignored("this event is not used");
        }
    }
    tx.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "accepted": true }))))
}
