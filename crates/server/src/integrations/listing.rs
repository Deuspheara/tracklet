//! `GET /workspaces/{id}/connectors`: every connector this server knows, as its description, with
//! whether it can be connected here and how many connections the workspace has. The connections
//! page of the web and desktop apps is drawn from it (ADR 0030).
//!
//! Owns: the route. Tables: `connections` (counted).
//! Not allowed: anything per connection (that is `connect`), or secrets.
use super::connect::allow;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use serde_json::{Value as J, json};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new().route("/workspaces/{id}/connectors", get(list))
}

async fn list(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let counts = sqlx::query!(
        r#"SELECT provider,
                  count(*) AS "connections!",
                  count(*) FILTER (WHERE revoked_at IS NOT NULL) AS "revoked!"
           FROM connections WHERE workspace_id = $1 GROUP BY provider"#,
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    let connectors: Vec<J> = st
        .integrations
        .connectors
        .values()
        .map(|entry| {
            let id = entry.connector.id();
            let count = counts.iter().find(|c| c.provider == id);
            json!({
                "connector": entry.connector.description(),
                "configured": entry.connector.configured(),
                // Signs in at the provider (`POST .../connect`) and/or takes a token
                // (`POST .../token`).
                "sign_in": entry.connector.connect.is_some(),
                "token": entry.connector.token.is_some(),
                "connections": count.map_or(0, |c| c.connections),
                "revoked": count.map_or(0, |c| c.revoked),
            })
        })
        .collect();
    Ok(Json(json!({
        "connectors": connectors,
        "background": st.integrations.temporal.is_some(),
    })))
}
