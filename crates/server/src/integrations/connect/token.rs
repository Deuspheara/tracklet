//! Connecting with a token a person made at the provider.
//!
//! Owns: `connect_with_token`.
//! Not allowed: writing anything at the provider, or answering or logging the token.
use super::store;
use crate::error::{ApiError, ApiResult};
use crate::integrations::contract::sync;
use crate::integrations::outbox::enqueue_sync;
use crate::state::AppState;
use axum::http::StatusCode;
use connectors::ConnectorError;
use uuid::Uuid;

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
        let external_id = &connected.connection.external_id;
        let old = store::drop_revoked(&mut tx, provider, external_id, ws).await?;
        if let Some(old) = old {
            enqueue_sync(&mut tx, old, sync::STOP).await?;
        }
    }
    let made = store::NewConnection {
        workspace: ws,
        external_id: &connected.connection.external_id,
        account: &connected.account,
        by,
        provider,
    };
    let kept = store::keep(&mut tx, made).await?;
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
