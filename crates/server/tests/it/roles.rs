//! Removing a person cuts what they held: their keys, the agents they added and the invitations
//! tied to them. An agent never reaches further than the admin who added it.
use crate::support::*;
use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::testkit::{tx, user_ctx};
use uuid::Uuid;

async fn sign_in(srv: &Srv, email: &str) -> (String, Uuid) {
    let body = json!({ "email": email });
    let (s, j) = srv
        .call(Method::POST, "/auth/dev-login", None, Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let account = text(&j["account_id"]).parse().unwrap();
    (text(&j["session_token"]), account)
}

async fn post(srv: &Srv, path: &str, token: &str, body: J) -> J {
    let (s, j) = srv.call(Method::POST, path, Some(token), Some(body)).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

async fn status(srv: &Srv, path: &str, token: &str) -> u16 {
    srv.call(Method::GET, path, Some(token), None).await.0
}

async fn join(
    srv: &Srv,
    ws: &str,
    owner: &str,
    email: &str,
    role: i64,
    team: &str,
) -> (String, Uuid) {
    let invite = json!({"email": email, "role": role, "team_id": team});
    let inv = post(srv, &format!("/workspaces/{ws}/invitations"), owner, invite).await;
    let (token, account) = sign_in(srv, email).await;
    let accept = json!({"token": inv["token"]});
    post(srv, "/invitations/accept", &token, accept).await;
    (token, account)
}

#[sqlx::test(migrations = "../../migrations")]
async fn removal_cuts_keys_agents_and_invitations(pool: PgPool) {
    let srv = replica(pool.clone(), |c| c.dev_auth = true).await;
    let (owner, owner_id) = sign_in(&srv, "alice@example.com").await;
    let body =
        json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"});
    let made = post(&srv, "/workspaces", &owner, body).await;
    let (ws, team) = (text(&made["id"]), text(&made["team_id"]));
    let base = format!("/workspaces/{ws}");
    let (ada, ada_id) = join(&srv, &ws, &owner, "ada@example.com", ROLE_ADMIN, &team).await;

    // A team Ada is not in takes no agent of theirs.
    let ws_id: Uuid = ws.parse().unwrap();
    let hidden = Uuid::now_v7();
    let ops = sync_server::default_team_ops(hidden, "Hidden", "HID", 0, &[owner_id]);
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws_id, owner_id), tx(ops))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");
    let body = json!({"name": "Bot", "team_ids": [hidden]});
    let (s, j) = srv
        .call(
            Method::POST,
            &format!("{base}/agents"),
            Some(&ada),
            Some(body),
        )
        .await;
    assert_eq!(s, 403, "{j}");

    let body = json!({"name": "Bot", "team_ids": [team]});
    let agent = post(&srv, &format!("{base}/agents"), &ada, body).await;
    let bot = text(&agent["token"]);
    let pat = post(&srv, &format!("{base}/tokens"), &ada, json!({"name": "ci"})).await;
    let pat = text(&pat["token"]);
    // An invitation Ada sent and has not been answered.
    let invite = json!({"email": "friend@example.com", "role": ROLE_MEMBER, "team_id": team});
    let pending = post(&srv, &format!("{base}/invitations"), &ada, invite).await;

    let members = format!("/api/v1/members?workspace={ws}");
    assert_eq!(status(&srv, &members, &bot).await, 200);
    assert_eq!(status(&srv, &members, &pat).await, 200);

    let seat = Uuid::new_v5(&NS, format!("{ada_id}/ws").as_bytes());
    let remove = vec![Op::Delete {
        model: ModelKind::Membership,
        id: seat,
    }];
    let gone = srv
        .state
        .engine
        .mutate(&user_ctx(ws_id, owner_id), tx(remove))
        .await
        .unwrap();
    assert!(matches!(gone, ServerMsg::Ack { .. }), "{gone:?}");

    assert_eq!(status(&srv, &members, &pat).await, 401);
    assert_eq!(status(&srv, &members, &bot).await, 401);
    let (s, j) = srv.call(Method::GET, &members, Some(&owner), None).await;
    assert_eq!(s, 200, "{j}");
    let listed = j["members"].to_string();
    assert!(!listed.contains("ada@example.com"), "{listed}");
    let (friend, _) = sign_in(&srv, "friend@example.com").await;
    let accept = json!({"token": pending["token"]});
    let (s, j) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&friend),
            Some(accept),
        )
        .await;
    assert_ne!(s, 200, "{j}");
    let held: bool = sqlx::query_scalar("SELECT holds_role($1, $2)")
        .bind(ws_id)
        .bind(ada_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!held);
}
