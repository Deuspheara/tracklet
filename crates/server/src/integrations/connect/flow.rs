//! Signing in at the provider: the value that goes out, and what is kept when it comes back.
//!
//! Owns: `begin`, `claim`, `finish`, `Outcome`.
//! Not allowed: keeping anything the browser claims, or a token anywhere but the vault.
use super::store;
use crate::error::{ApiError, ApiResult};
use crate::integrations::Entry;
use crate::integrations::contract::sync;
use crate::integrations::outbox::enqueue_sync;
use crate::state::{AppState, hash_token, new_token};
use connectors::{
    Connect, ConnectReturn, Connected, ConnectionRef, ConnectorError, Provider, Returned,
};
use std::collections::BTreeMap;
use uuid::Uuid;

/// A connect flow must come back within this long.
const STATE_MINUTES: i32 = 10;

/// Keep a value that works once for `account`, and answer where to send the person with it.
pub(super) async fn begin(
    st: &AppState,
    connect: &dyn Connect,
    account: Uuid,
    ws: Uuid,
    provider: &str,
) -> ApiResult<String> {
    let state = new_token("ghc");
    // 32 random bytes, written as PKCE asks (43 characters).
    let verifier = new_token("v").split_off(2);
    store::sweep_states(&st.pg).await?;
    let kept = store::NewState {
        state_hash: hash_token(&state),
        workspace: ws,
        account,
        minutes: STATE_MINUTES,
        provider,
        verifier: verifier.clone(),
    };
    store::keep_state(&st.pg, kept).await?;
    connect
        .begin_connect(&state, &verifier)
        .map_err(ApiError::internal)
}

/// The flow a browser came back to.
pub(super) struct Claimed {
    pub workspace: Uuid,
    verifier: String,
}

/// The workspace and verifier of the flow that sent `state`. The value works once, for the
/// person it was made for, for a few minutes, and only comes back through the connector it was
/// made for.
pub(super) async fn claim(
    st: &AppState,
    state: &str,
    account: Uuid,
    provider: &str,
) -> ApiResult<Claimed> {
    let began = store::claim_state(&st.pg, hash_token(state), account, provider)
        .await?
        .ok_or_else(|| ApiError::bad("this link has expired or was used: connect again"))?;
    Ok(Claimed {
        workspace: began.workspace_id,
        verifier: began.verifier.unwrap_or_default(),
    })
}

/// What the person is told on the settings page.
pub(super) enum Outcome {
    Problem(String),
    /// The account that is now connected.
    Connected(String),
}

/// Check what came back with the provider and keep the connection.
pub(super) async fn finish(
    st: &AppState,
    entry: &Entry,
    connect: &dyn Connect,
    by: Uuid,
    claimed: Claimed,
    provider: &str,
    query: &BTreeMap<String, String>,
) -> ApiResult<Outcome> {
    let Claimed {
        workspace: ws,
        verifier,
    } = claimed;
    let returned = match connect.read_return(query) {
        Returned::Back(back) => ConnectReturn { verifier, ..back },
        Returned::Waiting(say) => return Ok(Outcome::Problem(say)),
    };
    let name = entry.connector.description().name;
    let connected = match connect.finish_connect(&returned).await {
        Ok(connected) => connected,
        Err(e @ (ConnectorError::Refused(_) | ConnectorError::NotFound)) => {
            tracing::warn!(%ws, account = %by, %provider, error = %e, "connect refused");
            return Ok(Outcome::Problem(e.to_string()));
        }
        Err(e) => {
            tracing::warn!(%ws, %provider, error = %e, "connect failed");
            let say = format!("{name} could not be asked: try again in a moment");
            return Ok(Outcome::Problem(say));
        }
    };
    // A connector answers only for itself.
    if connected.connection.provider.name() != provider {
        return Err(ApiError::internal("a connector answered for another"));
    }
    // Tokens are kept only with the vault's keys; a connector that hands some over needs them.
    if let (Some(t), None) = (&connected.tokens, &st.cfg.vault_keys) {
        let _ = connect.release_tokens(t).await;
        let say = "this server has no token vault (TOKEN_VAULT_KEYS_FILE)";
        return Ok(Outcome::Problem(say.to_string()));
    }
    // One Slack workspace (or Microsoft tenant) per Tracklet workspace: channels and people are
    // kept per connection, and a second would leave half of them to the wrong token (ADR 0032,
    // ADR 0035).
    if provider == Provider::Slack.name() || provider == Provider::Teams.name() {
        let external_id = &connected.connection.external_id;
        let other = store::other_account(&st.pg, ws, provider, external_id).await?;
        if other.is_some() {
            let say = if provider == Provider::Teams.name() {
                "another Microsoft organisation is connected: disconnect it first"
            } else {
                "another Slack workspace is connected: disconnect it first"
            };
            return Ok(Outcome::Problem(say.to_string()));
        }
    }
    let Some(id) = keep(st, entry, connect, &connected, ws, by, provider).await? else {
        let say = "that account is connected to another workspace";
        return Ok(Outcome::Problem(say.to_string()));
    };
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
        crate::integrations::sentry::connected(st, ws, id, by).await?;
    }
    tracing::info!(%ws, account = %by, connection = %id, %provider, "connected");
    Ok(Outcome::Connected(connected.account))
}

/// Write the connection and its tokens in one transaction: its id, or `None` (and the tokens
/// given back) when another workspace holds the account.
async fn keep(
    st: &AppState,
    entry: &Entry,
    connect: &dyn Connect,
    connected: &Connected,
    ws: Uuid,
    by: Uuid,
    provider: &str,
) -> ApiResult<Option<Uuid>> {
    let personal = entry.connector.description().personal_grant;
    let mut tx = st.pg.begin().await?;
    // A connector that keeps a person's tokens starts a revoked connection afresh, under a new
    // id: hooks made for the old one never verify again (ADR 0031). An installation's connection
    // (Slack, Sentry) keeps its id, so its channels, linked people and links stay (ADR 0032).
    if connected.tokens.is_some() && personal {
        let external_id = &connected.connection.external_id;
        let old = store::drop_revoked(&mut tx, provider, external_id, ws).await?;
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
        let external_id = &connected.connection.external_id;
        store::move_installation(&mut tx, ws, provider, account, external_id).await?;
    }
    // Reconnecting makes the person who signed in the one the tokens belong to.
    let made = store::NewConnection {
        workspace: ws,
        external_id: &connected.connection.external_id,
        account: &connected.account,
        by,
        provider,
    };
    let kept = store::keep(&mut tx, made).await?;
    let Some(id) = kept else {
        drop(tx);
        if let Some(t) = &connected.tokens {
            let _ = connect.release_tokens(t).await;
        }
        return Ok(None);
    };
    // What a reconnect replaces is given back once the new pair is kept.
    let mut replaced = None;
    if let (Some(tokens), Some(keys)) = (&connected.tokens, &st.cfg.vault_keys) {
        // Under the tokens' lock: a refresh running now finishes first, and what it kept is
        // the pair replaced.
        crate::vault::lock(&mut tx, id).await?;
        replaced = crate::vault::held_in(&mut tx, keys, id, provider).await?;
        crate::vault::store(&mut tx, keys, id, provider, tokens)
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
    Ok(Some(id))
}
