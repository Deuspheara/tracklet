//! The MCP server over Streamable HTTP: `/mcp`, and `/mcp/readonly` with the reading tools
//! only. A request needs an agent or personal API token, or an OAuth access token, as its bearer;
//! every tool call is then made on this server's own API with that token, so permissions, scopes
//! and rate limits are exactly those of the API. An AI assistant's OAuth token is gated: its
//! writing tools go through the agent gate. Without a token the answer names where to sign in. `?workspace=<id>` picks the workspace for tokens not pinned to one.
//!
//! Owns: `with_mcp`. Entry point: `router` (`lib.rs`). Depends on: the `mcp` crate (tools).
//! Invariant: nothing is kept between requests, so any instance can answer any of them.
use crate::{
    error::ApiError,
    state::{AppState, GrantKind},
};
use ::mcp::{Api, ApiReply, ApiRequest, Open, Remote, Tracklet};
use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use rmcp::ErrorData;
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};
use std::sync::Arc;
use tower::ServiceExt as _;

/// Largest API reply passed to a tool (an attachment of 5 MB, encoded).
const REPLY_LIMIT: usize = 12 * 1024 * 1024;

/// This server's API, called in process as one token.
struct InProcess {
    api: Router,
    token: String,
}

impl Api for InProcess {
    fn send(&self, r: ApiRequest) -> ApiReply {
        let mut uri = r.path;
        if !r.query.is_empty() {
            let query = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(&r.query)
                .finish();
            uri = format!("{uri}?{query}");
        }
        let mut request = Request::builder()
            .method(r.method)
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.token));
        let body = match r.body {
            Some(json) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        let api = self.api.clone();
        Box::pin(async move {
            let request = request.body(body).map_err(|e| e.to_string())?;
            let response = match api.oneshot(request).await {
                Ok(response) => response,
                Err(never) => match never {},
            };
            let status = response.status().as_u16();
            let bytes = axum::body::to_bytes(response.into_body(), REPLY_LIMIT)
                .await
                .map_err(|e| e.to_string())?;
            Ok((status, String::from_utf8_lossy(&bytes).into_owned()))
        })
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .filter(|t| !t.is_empty())
}

/// Marks a request whose writes go through the agent gate (an AI assistant's OAuth token).
#[derive(Clone, Copy)]
struct Gated;

/// Refuse a request without a valid token before it reaches the protocol, so a client learns at
/// once that it needs one and where to get it (RFC 9728).
async fn signed_in(State(st): State<AppState>, mut request: Request, next: Next) -> Response {
    let checked = match bearer(request.headers()) {
        Some(token) => st.authenticate(token).await,
        None => Err(ApiError::unauthorized()),
    };
    match checked {
        Ok(a) => {
            if a.oauth_grant()
                .is_some_and(|g| g.kind == GrantKind::Assistant)
            {
                request.extensions_mut().insert(Gated);
            }
            next.run(request).await
        }
        Err(e) => {
            let unauthorized = e.0 == axum::http::StatusCode::UNAUTHORIZED;
            let mut response = e.into_response();
            let challenge = crate::oauth::metadata::mcp_challenge(&st.cfg.public_url);
            if let (true, Ok(value)) = (unauthorized, challenge.parse()) {
                response
                    .headers_mut()
                    .insert(header::WWW_AUTHENTICATE, value);
            }
            response
        }
    }
}

/// Who may be named in the `Host` header: this machine, and the public address.
fn hosts(public_url: &str) -> Vec<String> {
    let mut hosts: Vec<String> = ["localhost", "127.0.0.1", "::1"].map(String::from).into();
    if let Ok(url) = url::Url::parse(public_url)
        && let Some(host) = url.host_str()
    {
        hosts.push(host.to_string());
    }
    hosts
}

fn open(api: Router) -> Open {
    Arc::new(move |context| {
        let missing = || ErrorData::invalid_request("a bearer token is required", None);
        let parts = context
            .extensions
            .get::<axum::http::request::Parts>()
            .ok_or_else(missing)?;
        let token = bearer(&parts.headers).ok_or_else(missing)?.to_string();
        let workspace = parts.uri.query().and_then(|q| {
            url::form_urlencoded::parse(q.as_bytes())
                .find(|(k, _)| k == "workspace")
                .map(|(_, v)| v.into_owned())
        });
        let gated = parts.extensions.get::<Gated>().is_some();
        let api = InProcess {
            api: api.clone(),
            token,
        };
        let tracklet = Tracklet::new(Arc::new(api), workspace);
        Ok(if gated { tracklet.gated() } else { tracklet })
    })
}

/// `api` (the routes the tools call) plus the two MCP endpoints.
pub fn with_mcp(api: Router<AppState>, st: AppState) -> Router<AppState> {
    let inner: Router = api.clone().with_state(st.clone());
    let mut config = StreamableHttpServerConfig::default();
    config.legacy_session_mode = false;
    config.json_response = true;
    config.allowed_hosts = hosts(&st.cfg.public_url);
    // Agents send no `Origin`; a web page calling this from a browser is refused.
    let config = config.enforce_origin_validation();
    let endpoint = |read_only: bool| {
        let remote = Remote::new(open(inner.clone()), read_only);
        StreamableHttpService::new(
            move || Ok(remote.clone()),
            Arc::new(NeverSessionManager::default()),
            config.clone(),
        )
    };
    let endpoints: Router<AppState> = Router::new()
        .route_service("/mcp", endpoint(false))
        .route_service("/mcp/readonly", endpoint(true))
        .layer(middleware::from_fn_with_state(st, signed_in));
    api.merge(endpoints)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_public_host_is_accepted_beside_this_machine() {
        let hosts = hosts("https://tracker.example.test:8443/base");
        assert!(hosts.contains(&"tracker.example.test".to_string()));
        assert!(hosts.contains(&"127.0.0.1".to_string()));
        assert_eq!(super::hosts("not a url").len(), 3);
    }
}
