//! What a client reads to find its way: the authorization server's metadata (RFC 8414) and the
//! protected resources' (RFC 9728), for the API and for `/mcp`.
//!
//! Owns: `authorization_server`, `protected_resource`, `protected_mcp`, `mcp_challenge`.
//! Not allowed: IO.
use crate::state::AppState;
use axum::{Json, extract::State};
use serde_json::{Value as J, json};

/// What the API and `/mcp` take.
const SCOPES: [&str; 4] = ["read", "comment", "write", "webhooks"];
/// What an assistant on `/mcp` may hold.
const MCP_SCOPES: [&str; 2] = ["read", "write"];

fn base(st: &AppState) -> &str {
    st.cfg.public_url.trim_end_matches('/')
}

/// `GET /.well-known/oauth-authorization-server`.
pub async fn authorization_server(State(st): State<AppState>) -> Json<J> {
    let b = base(&st);
    let mut doc = json!({
        "issuer": b,
        "authorization_endpoint": format!("{b}/oauth/authorize"),
        "token_endpoint": format!("{b}/oauth/token"),
        "revocation_endpoint": format!("{b}/oauth/revoke"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none", "client_secret_basic", "client_secret_post"],
        "revocation_endpoint_auth_methods_supported": ["none", "client_secret_basic", "client_secret_post"],
        "scopes_supported": SCOPES,
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
    });
    if st.cfg.oauth_dynamic_registration {
        doc["registration_endpoint"] = json!(format!("{b}/oauth/register"));
    }
    Json(doc)
}

/// `GET /.well-known/oauth-protected-resource`: the API.
pub async fn protected_resource(State(st): State<AppState>) -> Json<J> {
    let b = base(&st);
    Json(json!({
        "resource": b,
        "authorization_servers": [b],
        "scopes_supported": SCOPES,
        "bearer_methods_supported": ["header"],
        "resource_name": "Tracklet",
    }))
}

/// `GET /.well-known/oauth-protected-resource/mcp`: the MCP server.
pub async fn protected_mcp(State(st): State<AppState>) -> Json<J> {
    let b = base(&st);
    Json(json!({
        "resource": format!("{b}/mcp"),
        "authorization_servers": [b],
        "scopes_supported": MCP_SCOPES,
        "bearer_methods_supported": ["header"],
        "resource_name": "Tracklet",
    }))
}

/// The `WWW-Authenticate` value `/mcp` answers a request without a valid token with.
pub fn mcp_challenge(public_url: &str) -> String {
    let b = public_url.trim_end_matches('/');
    format!(
        "Bearer resource_metadata=\"{b}/.well-known/oauth-protected-resource/mcp\", scope=\"{}\"",
        MCP_SCOPES.join(" ")
    )
}

/// Whether `resource` (RFC 8707) names this server or its MCP endpoint.
pub fn resource_ok(public_url: &str, resource: &str) -> bool {
    let b = public_url.trim_end_matches('/');
    let r = resource.trim_end_matches('/');
    r == b || r == format!("{b}/mcp") || r == format!("{b}/mcp/readonly")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_are_this_server_or_its_mcp() {
        let p = "https://t.example";
        assert!(resource_ok(p, "https://t.example"));
        assert!(resource_ok(p, "https://t.example/mcp"));
        assert!(resource_ok(p, "https://t.example/"));
        assert!(!resource_ok(p, "https://other.example/mcp"));
        assert!(
            mcp_challenge(p).contains("https://t.example/.well-known/oauth-protected-resource/mcp")
        );
    }
}
