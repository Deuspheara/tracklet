//! What a lower role, a deleted team or an API key may no longer do.
use crate::support::*;
use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::Store;
use sync_server::testkit::{tx, user_ctx};
use uuid::Uuid;

struct Acme {
    srv: Srv,
    owner: String,
    owner_id: Uuid,
    ws: Uuid,
    team: String,
}

impl Acme {
    async fn new(pool: PgPool) -> Self {
        let srv = replica(pool, |c| c.dev_auth = true).await;
        let (owner, owner_id) = sign_in(&srv, "alice@example.com").await;
        let body =
            json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"});
        let made = post(&srv, "/workspaces", &owner, body).await;
        Acme {
            ws: text(&made["id"]).parse().unwrap(),
            team: text(&made["team_id"]),
            srv,
            owner,
            owner_id,
        }
    }

    fn path(&self, tail: &str) -> String {
        format!("/workspaces/{}/{tail}", self.ws)
    }

    async fn invite(&self, by: &str, email: &str, role: i64, team: &str) -> J {
        let body = json!({"email": email, "role": role, "team_id": team});
        post(&self.srv, &self.path("invitations"), by, body).await
    }

    async fn join(&self, email: &str, role: i64, team: &str) -> (String, Uuid) {
        let inv = self.invite(&self.owner, email, role, team).await;
        let (token, account) = sign_in(&self.srv, email).await;
        let accept = json!({"token": inv["token"]});
        post(&self.srv, "/invitations/accept", &token, accept).await;
        (token, account)
    }

    async fn by_owner(&self, ops: Vec<Op>) {
        let done = self
            .srv
            .state
            .engine
            .mutate(&user_ctx(self.ws, self.owner_id), tx(ops))
            .await
            .unwrap();
        assert!(matches!(done, ServerMsg::Ack { .. }), "{done:?}");
    }

    /// The role `user` holds in the workspace itself.
    async fn role(&self, user: Uuid) -> Option<i64> {
        let rows = self
            .srv
            .state
            .store
            .by_index(self.ws, ModelKind::Membership, "user_id", user)
            .await
            .unwrap();
        rows.iter()
            .find(|r| r.id_field("team_id").is_none())
            .map(|r| r.int("role"))
    }

    async fn refused(&self, path: &str, token: &str, body: J) {
        let (s, j) = self
            .srv
            .call(Method::POST, path, Some(token), Some(body))
            .await;
        assert_eq!(s, 403, "{path}: {j}");
    }
}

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

#[sqlx::test(migrations = "../../migrations")]
async fn keys_and_agents_bring_nobody_in(pool: PgPool) {
    let acme = Acme::new(pool).await;
    let pat = post(
        &acme.srv,
        &acme.path("tokens"),
        &acme.owner,
        json!({"name": "ci"}),
    )
    .await;
    let bot = json!({"name": "Bot", "team_ids": [acme.team]});
    let agent = post(&acme.srv, &acme.path("agents"), &acme.owner, bot.clone()).await;
    acme.invite(&acme.owner, "eve@example.com", ROLE_MEMBER, &acme.team)
        .await;
    let (_, listed) = acme
        .srv
        .call(
            Method::GET,
            &acme.path("invitations"),
            Some(&acme.owner),
            None,
        )
        .await;
    let link = acme.path(&format!(
        "invitations/{}/link",
        text(&listed["invitations"][0]["id"])
    ));
    for key in [text(&pat["token"]), text(&agent["token"])] {
        let invite = json!({"email": "x@example.com", "role": ROLE_ADMIN});
        acme.refused(&acme.path("invitations"), &key, invite).await;
        acme.refused(&acme.path("agents"), &key, bot.clone()).await;
        acme.refused(&link, &key, json!({})).await;
        let other = json!({"name": "B", "slug": "b", "team_name": "B", "team_key": "BEE"});
        acme.refused("/workspaces", &key, other).await;
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lower_role_reaches_agents_and_pending_invitations(pool: PgPool) {
    let acme = Acme::new(pool.clone()).await;
    let (ada, ada_id) = acme.join("ada@example.com", ROLE_ADMIN, &acme.team).await;
    let mut agents = vec![];
    for name in ["One", "Two"] {
        let body = json!({"name": name, "team_ids": [acme.team]});
        let made = post(&acme.srv, &acme.path("agents"), &ada, body).await;
        agents.push(text(&made["agent_id"]).parse::<Uuid>().unwrap());
    }
    // The second as added by the first, as agents could before.
    sqlx::query("UPDATE agent_creators SET created_by = $1 WHERE agent_id = $2")
        .bind(agents[0])
        .bind(agents[1])
        .execute(&pool)
        .await
        .unwrap();
    for agent in &agents {
        acme.by_owner(vec![Op::Update {
            model: ModelKind::Membership,
            id: Uuid::new_v5(&NS, format!("{agent}/ws").as_bytes()),
            fields: Fields::from([("role".to_string(), Value::Int(ROLE_ADMIN))]),
        }])
        .await;
    }
    let pending = acme
        .invite(&ada, "friend@example.com", ROLE_ADMIN, &acme.team)
        .await;

    acme.by_owner(vec![Op::Update {
        model: ModelKind::Membership,
        id: Uuid::new_v5(&NS, format!("{ada_id}/ws").as_bytes()),
        fields: Fields::from([("role".to_string(), Value::Int(ROLE_MEMBER))]),
    }])
    .await;

    for agent in agents {
        assert_eq!(acme.role(agent).await, Some(ROLE_MEMBER));
    }
    let (friend, friend_id) = sign_in(&acme.srv, "friend@example.com").await;
    let accept = json!({"token": pending["token"]});
    let (s, j) = acme
        .srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&friend),
            Some(accept),
        )
        .await;
    assert_eq!(s, 400, "{j}");
    assert_eq!(acme.role(friend_id).await, None);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deleted_team_leaves_its_guest_a_guest(pool: PgPool) {
    let acme = Acme::new(pool).await;
    let side = Uuid::now_v7();
    acme.by_owner(sync_server::default_team_ops(
        side,
        "Side",
        "SIDE",
        0,
        &[acme.owner_id],
    ))
    .await;
    let (_, guest) = acme
        .join("gus@example.com", ROLE_GUEST, &side.to_string())
        .await;
    let before = acme.role(guest).await;
    assert!(before.is_none_or(|r| r == ROLE_GUEST), "{before:?}");
    let states = acme
        .srv
        .state
        .store
        .by_index(acme.ws, ModelKind::WorkflowState, "team_id", side)
        .await
        .unwrap();
    let mut gone: Vec<Op> = states
        .iter()
        .map(|r| Op::Delete {
            model: ModelKind::WorkflowState,
            id: r.id,
        })
        .collect();
    gone.push(Op::Delete {
        model: ModelKind::Team,
        id: side,
    });
    acme.by_owner(gone).await;
    assert_eq!(acme.role(guest).await, before);
}
