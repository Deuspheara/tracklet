//! What is done to a connection that exists: read again, disconnected, or let go.
//!
//! Owns: `sync_now`, `disconnect`, `release`.
//! Not allowed: checking the caller's rights (the route did).
use super::store;
use crate::error::{ApiError, ApiResult};
use crate::integrations::Entry;
use crate::integrations::contract::sync;
use crate::integrations::outbox::enqueue_sync;
use crate::state::AppState;
use axum::http::StatusCode;
use connectors::{ConnectionRef, ConnectorError, Provider};
use uuid::Uuid;

fn missing() -> ApiError {
    ApiError::not_found("no such connection")
}

pub(super) async fn sync_now(
    st: &AppState,
    ws: Uuid,
    provider: &str,
    connection: Uuid,
) -> ApiResult<()> {
    let mut tx = st.pg.begin().await?;
    if !store::exists(&mut tx, connection, ws, provider).await? {
        return Err(missing());
    }
    enqueue_sync(&mut tx, connection, sync::SYNC_NOW).await?;
    tx.commit().await?;
    Ok(())
}

/// Remove the app from the account and forget the connection, as `by` asked.
pub(super) async fn disconnect(
    st: &AppState,
    entry: &Entry,
    ws: Uuid,
    provider: &str,
    connection: Uuid,
    by: Uuid,
) -> ApiResult<()> {
    let external_id = store::external_id(&st.pg, connection, ws, provider)
        .await?
        .ok_or_else(missing)?;
    // The provider is asked first: while it cannot be reached the connection stays, to be tried
    // again. Without its settings on this server there is nobody to ask.
    if let Some(connect) = &entry.connector.connect {
        let r = ConnectionRef::new(Provider::new(provider), external_id).local(connection);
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
    store::delete(&mut tx, connection).await?;
    tx.commit().await?;
    tracing::info!(%ws, account = %by, %connection, %provider, "disconnected");
    Ok(())
}

/// Let go of a connection whose person can no longer hold it (they left the workspace or were
/// erased), or that the provider refuses: its hooks removed and tokens revoked at the provider,
/// best effort, then its tokens erased and the connection marked revoked, saying `why`. All of it
/// under the tokens' lock, so that no refresh brings them back.
pub async fn release(st: &AppState, connection: Uuid, why: &str) -> sqlx::Result<()> {
    let found = store::held(&st.pg, connection).await?;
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
