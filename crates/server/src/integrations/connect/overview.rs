//! What a connector's settings page shows of a workspace.
//!
//! Owns: `overview`.
//! Not allowed: writing anything, or checking rights (the route did).
use super::store;
use crate::error::ApiResult;
use crate::integrations::{Applier, Entry, Facts, Health, resources};
use crate::state::AppState;
use serde_json::{Value as J, json};
use uuid::Uuid;

/// Work this old still waiting for Temporal shows as delayed.
const DELAYED_AFTER_SECS: i64 = 60;

/// How many of a connection's latest skipped items its page shows.
const SKIPPED_SHOWN: i64 = 20;

/// `[{what, problem, at}]`, without the row ids that only kept the order stable.
fn skipped(rows: &J) -> J {
    let list = rows.as_array().map(Vec::as_slice).unwrap_or_default();
    J::Array(
        list.iter()
            .map(|r| json!({"what": r["what"], "problem": r["problem"], "at": r["at"]}))
            .collect(),
    )
}

pub(super) async fn overview(
    st: &AppState,
    entry: &Entry,
    ws: Uuid,
    provider: &str,
) -> ApiResult<J> {
    let rows = store::connections(&st.pg, ws, provider, SKIPPED_SHOWN).await?;
    let delayed = store::delayed_since(&st.pg, ws, provider, DELAYED_AFTER_SECS).await?;
    let connections: Vec<J> = rows
        .iter()
        .map(|c| {
            let facts = Facts {
                now: c.now,
                signed: c.signed,
                unannounced: c.unannounced,
                degraded: c.degraded,
                changed: c.changed,
                // Health does not depend on it.
                polled: false,
            };
            let health = match facts.health(&st.cfg.sync_times) {
                Health::Healthy => "healthy",
                Health::Unproven => "unproven",
                Health::Failing => "failing",
            };
            json!({
                "id": c.id,
                "account": c.account,
                "created_at": c.created,
                "revoked": c.revoked,
                "health": health,
                "synced_at": c.synced,
                "next_sync_at": c.next,
                "changed_at": c.changed,
                "problem": c.problem,
                "repositories": c.repositories,
                "tokens": c.tokens,
                // What it could not apply (a delivery, a change, an alert), newest first.
                "skipped": skipped(&c.skipped),
            })
        })
        .collect();
    let teams = if connections.is_empty() || entry.applier != Applier::CodeLinks {
        vec![]
    } else {
        crate::github::teams_with_rules(st, ws).await?
    };
    let described = entry.connector.description();
    let choices = if described.resources.as_ref().is_some_and(|r| r.per_team) {
        resources::choices(st, ws, provider).await?
    } else {
        vec![]
    };
    Ok(json!({
        "configured": entry.connector.configured(),
        // Signs in at the provider (`POST .../connect`) and/or takes a token (`POST .../token`).
        "sign_in": entry.connector.connect.is_some(),
        "token": entry.connector.token.is_some(),
        "background": st.integrations.temporal.is_some(),
        "connections": connections,
        "delayed_since": delayed,
        "teams": teams,
        "connector": described,
        "choices": choices,
        "resources": resources::known(st, ws, provider).await?,
        "labels": resources::labels(st, ws, provider).await?,
    }))
}
