//! A workspace always keeps an owner (TRK-196), end to end through the web's records, the route
//! the browser changes roles and removes members with: the last owner can neither step down nor
//! leave, and nothing changes; with a second owner, either can step down. The sync protocol
//! reaches the same rule (`sync_server/tests/last_owner.rs`); the public API and MCP have no way
//! to change a role.
use crate::support;

use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::*;
use sync_server::Store;
use uuid::Uuid;

/// The id of `user`'s workspace membership.
fn seat(user: &str) -> Uuid {
    Uuid::new_v5(&NS, format!("{user}/ws").as_bytes())
}

async fn records(srv: &Srv, session: &str, ws: &str, writes: J) -> (u16, J) {
    let answer = srv
        .http
        .post(format!("{}/api/web/workspaces/{ws}/records", srv.base))
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1")
        .json(&json!({ "writes": writes }))
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(J::Null))
}

fn role(user: &str, role: i64) -> J {
    json!({"action": "update", "model": "membership", "id": seat(user), "fields": {"role": role}})
}

async fn sign_in(srv: &Srv, email: &str) -> (String, String) {
    let (status, body) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({ "email": email })),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    (text(&body["session_token"]), text(&body["account_id"]))
}

async fn role_of(srv: &Srv, ws: &str, user: &str) -> Option<i64> {
    let row = srv
        .state
        .store
        .get(ws.parse().unwrap(), ModelKind::Membership, seat(user))
        .await
        .unwrap();
    row.map(|r| r.int("role"))
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_last_owner_neither_steps_down_nor_leaves_from_the_browser(pool: PgPool) {
    let (srv, _mail) = server(pool, |c| c.dev_auth = true).await;
    let (ada, ada_id) = sign_in(&srv, "ada@owner.test").await;
    let body = json!({ "name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG" });
    let (status, made) = srv
        .call(Method::POST, "/workspaces", Some(&ada), Some(body))
        .await;
    assert_eq!(status, 200, "{made}");
    let ws = text(&made["id"]);

    for write in [
        role(&ada_id, ROLE_ADMIN),
        json!({"action": "delete", "model": "membership", "id": seat(&ada_id)}),
    ] {
        let (status, refused) = records(&srv, &ada, &ws, json!([write])).await;
        assert!(status >= 400, "{status}: {refused}");
        assert!(
            text(&refused["error"]).contains("a workspace must keep an owner"),
            "{refused}"
        );
        assert_eq!(role_of(&srv, &ws, &ada_id).await, Some(ROLE_OWNER));
    }

    // Bea joins and is made owner: now Ada may step down.
    let invited = srv
        .call(
            Method::POST,
            &format!("/workspaces/{ws}/invitations"),
            Some(&ada),
            Some(json!({ "email": "bea@owner.test", "role": ROLE_MEMBER, "team_id": made["team_id"] })),
        )
        .await;
    assert_eq!(invited.0, 200, "{}", invited.1);
    let (bea, bea_id) = sign_in(&srv, "bea@owner.test").await;
    let accept = json!({ "token": invited.1["token"] });
    let (status, _) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&bea),
            Some(accept),
        )
        .await;
    assert_eq!(status, 200);
    let (status, said) = records(&srv, &ada, &ws, json!([role(&bea_id, ROLE_OWNER)])).await;
    assert_eq!(status, 200, "{said}");
    let (status, said) = records(&srv, &ada, &ws, json!([role(&ada_id, ROLE_ADMIN)])).await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(role_of(&srv, &ws, &ada_id).await, Some(ROLE_ADMIN));
    // Bea is the last owner now.
    let (status, refused) = records(&srv, &bea, &ws, json!([role(&bea_id, ROLE_MEMBER)])).await;
    assert!(status >= 400, "{status}: {refused}");
    assert_eq!(role_of(&srv, &ws, &bea_id).await, Some(ROLE_OWNER));
}
