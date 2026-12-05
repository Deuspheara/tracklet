//! Presence between two running sync clients (the desktop's runtime) through a real server: who
//! arrives on an issue hears of those already there at once, and leaving is told.
use crate::support;

use model::*;
use protocol::Codec;
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
use std::time::{Duration, Instant};
use support::*;
use sync_client::runtime::{RuntimeConfig, SyncHandle};
use uuid::Uuid;

async fn sign_in(srv: &Srv, email: &str) -> (String, Uuid) {
    let (status, body) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({ "email": email })),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    (
        text(&body["session_token"]),
        text(&body["account_id"]).parse().unwrap(),
    )
}

async fn client(srv: &Srv, who: &(String, Uuid), workspace: Uuid) -> SyncHandle {
    SyncHandle::start(
        RuntimeConfig {
            base_url: srv.base.clone(),
            token: who.0.clone(),
            workspace_id: workspace,
            user_id: who.1,
            client_id: Uuid::now_v7(),
            immediate: true,
            codec: Codec::default(),
        },
        None,
    )
    .await
}

/// Whether `watcher` comes to hear (or stops hearing) of `who` on `issue` within a few seconds.
async fn hears(
    watcher: &SyncHandle,
    other: &SyncHandle,
    issue: Uuid,
    who: Uuid,
    there: bool,
) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        watcher.pump();
        other.pump();
        let seen = watcher.presence_for(issue).iter().any(|p| p.user_id == who);
        if seen == there {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

#[sqlx::test(migrations = "../../migrations")]
async fn who_arrives_on_an_issue_hears_of_those_there_at_once(pool: PgPool) {
    let (srv, _mail) = support::server(pool, |c| c.dev_auth = true).await;
    let ada = sign_in(&srv, "ada@presence.test").await;
    let (status, made) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&ada.0),
            Some(json!({ "name": "P", "slug": "presence", "team_name": "Engineering", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let team = text(&made["team_id"]);
    let (_, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{ws}/invitations"),
            Some(&ada.0),
            Some(json!({ "email": "alan@presence.test", "role": ROLE_MEMBER, "team_id": team })),
        )
        .await;
    let alan = sign_in(&srv, "alan@presence.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&alan.0),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let (status, issue) = srv
        .call(
            Method::POST,
            "/api/v1/issues",
            Some(&ada.0),
            Some(json!({ "workspace": ws, "team": "ENG", "title": "Looked at" })),
        )
        .await;
    assert_eq!(status, 200, "{issue}");

    let first = client(&srv, &ada, ws).await;
    let second = client(&srv, &alan, ws).await;
    for c in [&first, &second] {
        assert!(c.wait_quiescent(Duration::from_secs(10)).await);
    }
    let issue = first
        .read(|c| {
            c.pool
                .dump()
                .iter()
                .find(|r| r.model == ModelKind::Issue)
                .map(|r| r.id)
        })
        .expect("the issue");

    first.send_presence(Some(issue), false, None);
    assert!(hears(&second, &first, issue, ada.1, true).await);
    // Forget that, as someone who was not listening yet, a moment later.
    second.0.presence.lock().clear();
    tokio::time::sleep(Duration::from_millis(150)).await;
    // Arriving is answered: no beat is waited for.
    second.send_presence(Some(issue), false, None);
    assert!(hears(&first, &second, issue, alan.1, true).await);
    assert!(hears(&second, &first, issue, ada.1, true).await);
    // Leaving is told, though it follows the arrival closely.
    second.send_presence(None, false, None);
    assert!(hears(&first, &second, issue, alan.1, false).await);
    first.shutdown();
    second.shutdown();
}
