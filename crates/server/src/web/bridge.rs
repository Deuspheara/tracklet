//! The account and workspace administration the server already offers (invitations, API tokens,
//! agents, webhooks, GitHub, upload links), reachable by the browser under `/api/web/core`.
//!
//! Those routes take a bearer token. Here the session is checked exactly as for every web route
//! (a cookie, including that a write comes from the app, or an installed app's token) and then
//! presented as that token, so the handlers and their permission checks are the same ones the
//! desktop app uses.
//! Owns: `routes`. Not allowed: handlers of its own.
use super::session::{self, WebAuth};
use crate::state::AppState;
use axum::{
    Router,
    extract::{FromRequestParts, Request, State},
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};

pub fn routes(st: AppState) -> Router<AppState> {
    let core = Router::new()
        .merge(crate::auth::account_routes())
        .merge(crate::admin::routes())
        .merge(crate::github::admin_routes())
        .merge(crate::integrations::admin_routes())
        .merge(crate::import::runs::routes())
        .merge(crate::ai::routes())
        .merge(crate::outgoing::routes())
        .merge(crate::inbound::admin_routes())
        .merge(crate::attachments::presign_routes())
        .route_layer(middleware::from_fn_with_state(st, present_session));
    Router::new().nest("/api/web/core", core)
}

async fn present_session(State(st): State<AppState>, request: Request, next: Next) -> Response {
    let (mut parts, body) = request.into_parts();
    if let Err(refused) = WebAuth::from_request_parts(&mut parts, &st).await {
        return refused.into_response();
    }
    // The caller cannot choose the token: only the session just checked is presented.
    let bearer = session::presented(&parts.method, &parts.headers, &st.cfg.public_url)
        .ok()
        .and_then(|t| HeaderValue::from_str(&format!("Bearer {t}")).ok());
    parts.headers.remove(header::AUTHORIZATION);
    if let Some(bearer) = bearer {
        parts.headers.insert(header::AUTHORIZATION, bearer);
    }
    next.run(Request::from_parts(parts, body)).await
}
