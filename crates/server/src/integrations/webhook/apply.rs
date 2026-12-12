//! A verified delivery: the connection it is for, and what it asks of it.
//!
//! Owns: finding the connection, and storing the delivery with the signal that has it applied.
//! Not allowed: applying anything here, or answering with anything about a workspace.
use super::store;
use crate::integrations::contract::sync;
use crate::integrations::outbox::enqueue_sync;
use crate::{error::*, state::*};
use axum::{Json, http::StatusCode};
use connectors::{ConnectorEvent, Meaning, Webhook};
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub(super) type Reply = (StatusCode, Json<J>);

fn accepted(body: J) -> Reply {
    (StatusCode::ACCEPTED, Json(body))
}

fn ignored(why: &str) -> Reply {
    accepted(json!({ "ignored": why }))
}

fn gone() -> Reply {
    (
        StatusCode::GONE,
        Json(json!({ "ignored": "no such connection" })),
    )
}

/// The connection the delivery is for, or the answer when there is none.
async fn connection(
    st: &AppState,
    provider: &str,
    shared: bool,
    event: &ConnectorEvent,
) -> ApiResult<Result<Uuid, Reply>> {
    let found = match (&event.local_id, &event.external_id) {
        // The delivery's secret names Tracklet's connection: only a live one of this connector.
        (Some(local), _) => {
            let Ok(id) = Uuid::parse_str(local) else {
                return Ok(Err(gone()));
            };
            store::live(&st.pg, id, provider).await?
        }
        (None, Some(external_id)) => store::of_installation(&st.pg, provider, external_id).await?,
        (None, None) => return Ok(Err(ignored("it names no installation"))),
    };
    Ok(match found {
        Some(connection) => Ok(connection),
        None if shared => Err(gone()),
        None => Err(ignored("no workspace is connected to that installation")),
    })
}

pub(super) async fn apply(
    st: &AppState,
    hook: &dyn Webhook,
    provider: &str,
    event: &ConnectorEvent,
    bytes: &[u8],
) -> ApiResult<Reply> {
    let shared = hook.shared_senders();
    let connection = match connection(st, provider, shared, event).await? {
        Ok(connection) => connection,
        Err(reply) => return Ok(reply),
    };
    if shared && !st.webhooks.allow_hook(connection.as_bytes()) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too many deliveries",
        ));
    }
    let mut tx = st.pg.begin().await?;
    store::signed(&mut tx, connection).await?;
    match hook.meaning(event) {
        Meaning::Revoke if store::holds_tokens(&st.pg, connection).await? => {
            // Tokens the provider withdrew are erased with the connection's release
            // (Sentry's `installation.deleted`; ADR 0032).
            tx.commit().await?;
            let why = "the provider removed the connection: connect again";
            crate::integrations::release(st, connection, why).await?;
            return Ok(accepted(json!({ "accepted": true })));
        }
        meaning @ (Meaning::Revoke | Meaning::Restore) => {
            let revoked = meaning == Meaning::Revoke;
            store::set_revoked(&mut tx, connection, revoked).await?;
            // The workflow looks and finds the connection revoked, or back.
            enqueue_sync(&mut tx, connection, sync::SYNC_NOW).await?;
        }
        Meaning::Store => {
            // The signature covers only the body, so that is what identifies a delivery.
            let hash = Sha256::digest(bytes).to_vec();
            if !store::keep(&mut tx, connection, &hash, &event.kind, bytes).await? {
                tx.commit().await?;
                return Ok(accepted(json!({ "duplicate": true })));
            }
            enqueue_sync(&mut tx, connection, sync::EVENT).await?;
        }
        Meaning::Ignore => {
            tx.commit().await?;
            return Ok(ignored("this event is not used"));
        }
    }
    tx.commit().await?;
    Ok(accepted(json!({ "accepted": true })))
}
