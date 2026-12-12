//! `POST /webhooks/connectors/{provider}`: a connector's one webhook (`/webhooks/github-app` is
//! GitHub's, as it always was). In order: rate limit per address, content type and size, a bounded
//! read, the signature over the exact bytes, then the delivery is stored with the signal that has
//! it applied, and answered at once. Connectors whose senders many customers share (GitLab) are
//! limited per verified connection instead, and a delivery for a connection nobody has, or one
//! revoked, is answered `410 Gone` so that the provider turns the hook off.
//!
//! Owns: the routes. `check`: what is verified first. `apply`: what a verified delivery asks.
//! `store`: its queries. Tables: `connector_events`, `connections` (what deliveries say of them).
//! Not allowed: applying anything here, or answering with anything about a workspace.
use crate::{error::*, state::*, throttle::ClientIp};
use apply::Reply;
use axum::extract::Path;
use axum::{
    Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use connectors::Provider;

mod apply;
mod check;
mod store;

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
) -> ApiResult<Reply> {
    receive(st, Provider::Github.name(), address, headers, body).await
}

async fn by_connector(
    st: State<AppState>,
    Path(provider): Path<String>,
    address: ClientIp,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<Reply> {
    receive(st, &provider, address, headers, body).await
}

fn refuse(status: StatusCode, why: &str) -> ApiError {
    ApiError(status, why.into())
}

async fn receive(
    State(st): State<AppState>,
    provider: &str,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<Reply> {
    let Some(hook) = st
        .integrations
        .get(provider)
        .and_then(|e| e.connector.webhook.clone())
    else {
        return Err(ApiError::not_found("no such webhook"));
    };
    check::headers(&st, &*hook, &address, &headers)?;
    let mut slot = st
        .webhooks
        .slot((!hook.shared_senders()).then_some(address.as_str()))
        .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "busy, deliver again"))?;
    let bytes = check::body(body).await?;
    let event = check::signature(&st, &*hook, &headers, &bytes).await?;
    slot.proven();
    apply::apply(&st, &*hook, provider, &event, &bytes).await
}
