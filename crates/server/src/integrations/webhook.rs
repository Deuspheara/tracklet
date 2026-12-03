//! `POST /webhooks/connectors/{provider}`: a connector's one webhook (`/webhooks/github-app` is
//! GitHub's, as it always was). In order: rate limit per address, content type and size, a bounded
//! read, the signature over the exact bytes, then the delivery is stored with the signal that has
//! it applied, and answered at once.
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

async fn receive(
    State(st): State<AppState>,
    provider: &str,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<(StatusCode, Json<J>)> {
    if !st.webhooks.allow_address(&address) {
        return Err(refuse(StatusCode::TOO_MANY_REQUESTS, "too many deliveries"));
    }
    let Some(hook) = st
        .integrations
        .get(provider)
        .and_then(|e| e.connector.webhook.clone())
    else {
        return Err(ApiError::not_found("no such webhook"));
    };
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
    let large = || refuse(StatusCode::PAYLOAD_TOO_LARGE, "the delivery is too large");
    let max = crate::github::MAX_BODY;
    let declared =
        text(&headers, header::CONTENT_LENGTH.as_str()).and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|l| l > max) {
        return Err(large());
    }
    let _slot = st
        .webhooks
        .slot()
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
    let kind_header = hook.kind_header();
    let kind = text(&headers, kind_header)
        .ok_or_else(|| ApiError::bad(format!("the {kind_header} header is missing")))?;
    let event = match hook.verify_webhook(kind, signature, &bytes) {
        Ok(event) => event,
        Err(ConnectorError::Refused(why)) => {
            // A wrong secret, or a stranger: nothing in the body can be believed, so the
            // operator hears of it, and no connection is blamed.
            super::alerts::note(&st.pg, super::alerts::BAD_SIGNATURE).await?;
            return Err(refuse(StatusCode::UNAUTHORIZED, &why));
        }
        Err(e) => return Err(ApiError::bad(e.to_string())),
    };
    let ignored = |why: &str| Ok((StatusCode::ACCEPTED, Json(json!({ "ignored": why }))));
    let Some(external_id) = event.external_id.clone() else {
        return ignored("it names no installation");
    };
    let found = sqlx::query_scalar!(
        "SELECT id FROM connections WHERE provider = $1 AND external_id = $2",
        provider,
        external_id
    )
    .fetch_optional(&st.pg)
    .await?;
    let Some(connection) = found else {
        return ignored("no workspace is connected to that installation");
    };
    let mut tx = st.pg.begin().await?;
    sqlx::query!(
        "UPDATE connections SET signed_at = now() WHERE id = $1",
        connection
    )
    .execute(&mut *tx)
    .await?;
    match hook.meaning(&event) {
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
