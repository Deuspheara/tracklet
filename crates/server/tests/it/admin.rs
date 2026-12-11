//! Settings administration end to end (real axum + Postgres + WebSockets): list / revoke invitations
//! and API tokens, authorisation, and revocation across two replicas including open sockets.
use bus::{Bus, MemoryBus};
use futures::{SinkExt, StreamExt};
use model::*;
use protocol::*;
use serde_json::{Value as J, json};
use server::{config::Config, router, state_from_pool};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

#[derive(Clone)]
struct Srv {
    base: String,
    http: reqwest::Client,
}

/// One replica. Replicas given the same `bus` hear each other (as with NATS).
async fn replica(pool: PgPool, bus: Arc<dyn Bus>) -> Srv {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    cfg.rate_limit_per_sec = 10_000.0;
    let app = router(state_from_pool(cfg, pool, bus, None).unwrap());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Srv {
        base: format!("http://{addr}"),
        http: reqwest::Client::new(),
    }
}

impl Srv {
    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        tok: Option<&str>,
        body: Option<J>,
    ) -> (u16, J) {
        let mut r = self.http.request(method, format!("{}{path}", self.base));
        if let Some(t) = tok {
            r = r.bearer_auth(t);
        }
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
    }
    async fn post(&self, path: &str, tok: &str, body: J) -> (u16, J) {
        self.call(reqwest::Method::POST, path, Some(tok), Some(body))
            .await
    }
    async fn get(&self, path: &str, tok: &str) -> (u16, J) {
        self.call(reqwest::Method::GET, path, Some(tok), None).await
    }
    async fn delete(&self, path: &str, tok: &str) -> (u16, J) {
        self.call(reqwest::Method::DELETE, path, Some(tok), None)
            .await
    }
    async fn login(&self, email: &str) -> String {
        let (s, j) = self
            .call(
                reqwest::Method::POST,
                "/auth/dev-login",
                None,
                Some(json!({ "email": email })),
            )
            .await;
        assert_eq!(s, 200, "{j}");
        text(&j["session_token"])
    }
}

fn text(v: &J) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_string()
}

struct Acme {
    id: Uuid,
    team: Uuid,
    owner: String,
}

async fn acme(srv: &Srv) -> Acme {
    let owner = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            &owner,
            json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    Acme {
        id: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        owner,
    }
}

/// Invite `email` and accept as that account; returns its session token.
async fn join(srv: &Srv, a: &Acme, email: &str, role: i64) -> String {
    let (s, inv) = srv
        .post(
            &format!("/workspaces/{}/invitations", a.id),
            &a.owner,
            json!({"email": email, "role": role, "team_id": a.team}),
        )
        .await;
    assert_eq!(s, 200, "{inv}");
    let tok = srv.login(email).await;
    let (s, j) = srv
        .post("/invitations/accept", &tok, json!({"token": inv["token"]}))
        .await;
    assert_eq!(s, 200, "{j}");
    tok
}

fn list<'a>(j: &'a J, key: &str) -> &'a Vec<J> {
    j[key]
        .as_array()
        .unwrap_or_else(|| panic!("no `{key}`: {j}"))
}

#[sqlx::test(migrations = "../../migrations")]
async fn invitations_list_revoke_and_new_link(pool: PgPool) {
    let srv = replica(pool, Arc::new(MemoryBus::new())).await;
    let a = acme(&srv).await;
    let base = format!("/workspaces/{}/invitations", a.id);
    let member = join(&srv, &a, "mel@example.com", ROLE_MEMBER).await;

    let (s, first) = srv
        .post(
            &base,
            &a.owner,
            json!({"email": "Bob@Example.com", "role": 1}),
        )
        .await;
    assert_eq!(s, 200, "{first}");
    // Inviting the same address again replaces the pending invitation.
    let (_, second) = srv
        .post(
            &base,
            &a.owner,
            json!({"email": "bob@example.com", "role": 2}),
        )
        .await;
    let bob = srv.login("bob@example.com").await;
    let (s, _) = srv
        .post(
            "/invitations/accept",
            &bob,
            json!({"token": first["token"]}),
        )
        .await;
    assert_eq!(s, 400, "superseded code");

    // Only admins and owners may list, revoke or rotate.
    let (s, l) = srv.get(&base, &a.owner).await;
    assert_eq!(s, 200, "{l}");
    let rows = list(&l, "invitations");
    assert_eq!(rows.len(), 1, "accepted invitations are not pending: {l}");
    assert_eq!(rows[0]["email"], "bob@example.com");
    assert_eq!(rows[0]["role"], 2);
    assert_eq!(rows[0]["invited_by"], "alice");
    assert!(rows[0]["created_at"].as_i64().unwrap() > 0);
    assert!(rows[0]["expires_at"].as_i64() > rows[0]["created_at"].as_i64());
    let raw = l.to_string();
    assert!(!raw.contains("inv_") && !raw.contains("token"), "{raw}");
    let inv = text(&rows[0]["id"]);
    for who in [&member, &bob] {
        assert_eq!(srv.get(&base, who).await.0, 403);
        assert_eq!(srv.delete(&format!("{base}/{inv}"), who).await.0, 403);
        let rotate = srv
            .post(&format!("{base}/{inv}/link"), who, json!({}))
            .await;
        assert_eq!(rotate.0, 403);
    }
    assert_eq!(
        srv.call(reqwest::Method::GET, &base, None, None).await.0,
        401
    );

    // "Copy invite link" issues a new secret; the emailed one stops working.
    let (s, link) = srv
        .post(&format!("{base}/{inv}/link"), &a.owner, json!({}))
        .await;
    assert_eq!(s, 200, "{link}");
    assert_eq!(
        text(&link["link"]),
        format!("tracklet://invite/{}", text(&link["token"]))
    );
    let (s, _) = srv
        .post(
            "/invitations/accept",
            &bob,
            json!({"token": second["token"]}),
        )
        .await;
    assert_eq!(s, 400, "rotated code");
    // The wrong account cannot use it, and does not consume it either.
    let (s, _) = srv
        .post(
            "/invitations/accept",
            &member,
            json!({"token": link["token"]}),
        )
        .await;
    assert_eq!(s, 403);
    assert_eq!(
        list(&srv.get(&base, &a.owner).await.1, "invitations").len(),
        1
    );

    // Revoked: can no longer be accepted, disappears from the list, cannot be revoked twice.
    let (s, _) = srv.delete(&format!("{base}/{inv}"), &a.owner).await;
    assert_eq!(s, 200);
    let (s, _) = srv
        .post("/invitations/accept", &bob, json!({"token": link["token"]}))
        .await;
    assert_eq!(s, 400, "revoked code");
    assert!(list(&srv.get(&base, &a.owner).await.1, "invitations").is_empty());
    assert_eq!(srv.delete(&format!("{base}/{inv}"), &a.owner).await.0, 404);
    assert_eq!(
        srv.get(&format!("/api/v1/teams?workspace={}", a.id), &bob)
            .await
            .0,
        403
    );

    // An admin of another workspace cannot reach this invitation through their own.
    let (_, third) = srv
        .post(&base, &a.owner, json!({"email": "carol@example.com"}))
        .await;
    assert!(third["invited"].as_bool().unwrap());
    let id = text(&list(&srv.get(&base, &a.owner).await.1, "invitations")[0]["id"]);
    let (_, other) = srv
        .post(
            "/workspaces",
            &bob,
            json!({"name": "Other", "slug": "other"}),
        )
        .await;
    let theirs = format!("/workspaces/{}/invitations/{id}", text(&other["id"]));
    assert_eq!(srv.delete(&theirs, &bob).await.0, 404);
    assert_eq!(
        list(&srv.get(&base, &a.owner).await.1, "invitations").len(),
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn token_list_hides_secrets_and_scopes_visibility(pool: PgPool) {
    let srv = replica(pool, Arc::new(MemoryBus::new())).await;
    let a = acme(&srv).await;
    let base = format!("/workspaces/{}/tokens", a.id);
    let member = join(&srv, &a, "mel@example.com", ROLE_MEMBER).await;

    let (s, agent) = srv
        .post(
            &format!("/workspaces/{}/agents", a.id),
            &a.owner,
            json!({"name": "triage-bot", "team_ids": [a.team], "scopes": "read comment"}),
        )
        .await;
    assert_eq!(s, 200, "{agent}");
    let (_, owner_pat) = srv
        .post(&base, &a.owner, json!({"name": "owner cli"}))
        .await;
    let (_, mel_pat) = srv
        .post(&base, &member, json!({"name": "mel cli", "scopes": "read"}))
        .await;

    let (s, l) = srv.get(&base, &a.owner).await;
    assert_eq!(s, 200, "{l}");
    let rows = list(&l, "tokens");
    assert_eq!(rows.len(), 3, "sessions are not API tokens: {l}");
    let raw = l.to_string();
    for secret in [&agent["token"], &owner_pat["token"], &mel_pat["token"]] {
        assert!(!raw.contains(secret.as_str().unwrap()), "secret leaked");
    }
    assert!(!raw.contains("hash"));
    let by_name = |l: &J, n: &str| {
        list(l, "tokens")
            .iter()
            .find(|t| t["name"] == n)
            .cloned()
            .unwrap_or_else(|| panic!("no token {n}: {l}"))
    };
    let bot = by_name(&l, "triage-bot");
    assert_eq!(bot["kind"], "agent");
    assert_eq!(bot["scopes"], "read comment");
    assert!(bot["created_at"].as_i64().unwrap() > 0);
    assert!(bot["last_used_at"].is_null(), "never used yet");

    // Using a token records it.
    let tok = text(&agent["token"]);
    assert_eq!(srv.get("/api/v1/teams", &tok).await.0, 200);
    let (_, l) = srv.get(&base, &a.owner).await;
    assert!(by_name(&l, "triage-bot")["last_used_at"].as_i64().unwrap() > 0);

    // A member sees and revokes only their own personal tokens.
    let (s, mine) = srv.get(&base, &member).await;
    assert_eq!(s, 200);
    assert_eq!(list(&mine, "tokens").len(), 1, "{mine}");
    assert_eq!(list(&mine, "tokens")[0]["name"], "mel cli");
    for name in ["triage-bot", "owner cli"] {
        let id = text(&by_name(&l, name)["id"]);
        assert_eq!(srv.delete(&format!("{base}/{id}"), &member).await.0, 404);
    }
    // A read-only token cannot revoke, even for its own account.
    let mel_id = text(&by_name(&l, "mel cli")["id"]);
    let ro = text(&mel_pat["token"]);
    assert_eq!(srv.delete(&format!("{base}/{mel_id}"), &ro).await.0, 403);
    assert_eq!(
        srv.delete(&format!("{base}/{mel_id}"), &member).await.0,
        200
    );
    assert_eq!(
        srv.get(&format!("/api/v1/teams?workspace={}", a.id), &ro)
            .await
            .0,
        401
    );

    // Strangers and session ids are out of reach.
    let stranger = srv.login("eve@example.com").await;
    assert_eq!(srv.get(&base, &stranger).await.0, 403);
    let bot_id = text(&bot["id"]);
    assert_eq!(
        srv.delete(&format!("{base}/{bot_id}"), &stranger).await.0,
        403
    );
    assert_eq!(
        srv.delete(&format!("{base}/{bot_id}"), &a.owner).await.0,
        200
    );
    assert_eq!(
        srv.delete(&format!("{base}/{bot_id}"), &a.owner).await.0,
        404
    );
    assert_eq!(srv.get("/api/v1/teams", &tok).await.0, 401);
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// A live sync connection (bootstrap cursor, then Hello).
struct Live {
    ws: Socket,
    codec: Codec,
}

impl Live {
    async fn open(srv: &Srv, ws_id: Uuid, token: &str) -> Live {
        let bytes = srv
            .http
            .get(format!("{}/sync/bootstrap?workspace={ws_id}", srv.base))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let (mut buf, mut cursor) = (bytes.to_vec(), 0);
        while let Some(f) = read_length_prefixed(&mut buf) {
            if let BootstrapFrame::Meta { sync_id, .. } =
                Codec::default().decode::<BootstrapFrame>(&f).unwrap()
            {
                cursor = sync_id;
            }
        }
        let url = format!(
            "{}/sync/ws?workspace={ws_id}",
            srv.base.replace("http", "ws")
        );
        let (ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut c = Live {
            ws,
            codec: Codec::default(),
        };
        c.send(&ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: cursor,
            client_id: Uuid::now_v7(),
            token: token.into(),
        })
        .await;
        loop {
            match c.recv().await.expect("closed during handshake") {
                ServerMsg::Live { .. } => return c,
                ServerMsg::Reject { reason, .. } => panic!("rejected: {reason:?}"),
                _ => {}
            }
        }
    }
    async fn send(&mut self, m: &ClientMsg) {
        let _ = self
            .ws
            .send(Message::Binary(self.codec.encode(m).unwrap().into()))
            .await;
    }
    /// Next protocol message; `None` once the server closed the socket.
    async fn recv(&mut self) -> Option<ServerMsg> {
        loop {
            let next = tokio::time::timeout(Duration::from_secs(5), self.ws.next())
                .await
                .expect("timeout");
            match next {
                Some(Ok(Message::Binary(b))) => return Some(self.codec.decode(&b).unwrap()),
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
                Some(Ok(_)) => continue,
            }
        }
    }
    /// Everything left until the close: it must be the rejection, never data or an ack.
    async fn assert_cut_off(mut self) {
        let first = self.recv().await.expect("a reason before closing");
        assert!(
            matches!(
                first,
                ServerMsg::Reject {
                    reason: RejectReason::Unauthorized,
                    ..
                }
            ),
            "{first:?}"
        );
        assert_eq!(self.recv().await, None);
    }
}

/// An agent token with write access plus its public id.
async fn agent_token(srv: &Srv, a: &Acme) -> (String, String) {
    let (s, ag) = srv
        .post(
            &format!("/workspaces/{}/agents", a.id),
            &a.owner,
            json!({"name": "bot", "team_ids": [a.team]}),
        )
        .await;
    assert_eq!(s, 200, "{ag}");
    let (_, l) = srv
        .get(&format!("/workspaces/{}/tokens", a.id), &a.owner)
        .await;
    (text(&ag["token"]), text(&list(&l, "tokens")[0]["id"]))
}

async fn titles(srv: &Srv, a: &Acme) -> Vec<String> {
    let (_, j) = srv
        .get(&format!("/api/v1/issues?workspace={}", a.id), &a.owner)
        .await;
    list(&j, "issues")
        .iter()
        .map(|i| text(&i["title"]))
        .collect()
}

fn rename_team(team: Uuid, name: &str) -> ClientMsg {
    ClientMsg::Tx(Transaction {
        tx_id: Uuid::now_v7(),
        ops: vec![Op::Update {
            model: ModelKind::Team,
            id: team,
            fields: Fields::from([("name".to_string(), Value::Str(name.into()))]),
        }],
        client_ts: 0,
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn revoking_closes_open_sockets_on_every_replica(pool: PgPool) {
    let bus: Arc<dyn Bus> = Arc::new(MemoryBus::new());
    let one = replica(pool.clone(), bus.clone()).await;
    let two = replica(pool, bus).await;
    let a = acme(&one).await;
    let (token, id) = agent_token(&one, &a).await;

    let here = Live::open(&one, a.id, &token).await;
    let there = Live::open(&two, a.id, &token).await;
    let mut owner = Live::open(&two, a.id, &a.owner).await;

    let (s, _) = one
        .delete(&format!("/workspaces/{}/tokens/{id}", a.id), &a.owner)
        .await;
    assert_eq!(s, 200);
    // Idle sockets are told and closed without sending anything.
    here.assert_cut_off().await;
    there.assert_cut_off().await;
    // HTTP on both replicas, and a new socket, are refused.
    for srv in [&one, &two] {
        assert_eq!(srv.get("/api/v1/teams", &token).await.0, 401);
    }
    let url = format!(
        "{}/sync/ws?workspace={}",
        two.base.replace("http", "ws"),
        a.id
    );
    let (ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let mut again = Live {
        ws,
        codec: Codec::default(),
    };
    again
        .send(&ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: 1,
            client_id: Uuid::now_v7(),
            token,
        })
        .await;
    again.assert_cut_off().await;
    // Other connections are untouched.
    owner.send(&ClientMsg::Ping(7)).await;
    loop {
        if owner.recv().await.expect("owner socket open") == ServerMsg::Pong(7) {
            break;
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn revoked_token_is_cut_off_even_if_the_announcement_is_lost(pool: PgPool) {
    // Separate buses: replica two never hears about the revocation made on replica one.
    let one = replica(pool.clone(), Arc::new(MemoryBus::new())).await;
    let two = replica(pool, Arc::new(MemoryBus::new())).await;
    let a = acme(&one).await;
    let (token, id) = agent_token(&one, &a).await;

    let mut writer = Live::open(&two, a.id, &token).await;
    let mut pinger = Live::open(&two, a.id, &token).await;
    let reader = Live::open(&two, a.id, &token).await;
    // Alive before: a ping is answered.
    pinger.send(&ClientMsg::Ping(1)).await;
    assert_eq!(pinger.recv().await, Some(ServerMsg::Pong(1)));
    let _ = pinger.recv().await; // Tip

    let (s, _) = one
        .delete(&format!("/workspaces/{}/tokens/{id}", a.id), &a.owner)
        .await;
    assert_eq!(s, 200);

    // A write is refused and not applied.
    writer.send(&rename_team(a.team, "Hijacked")).await;
    writer.assert_cut_off().await;
    let (_, t) = two
        .get(&format!("/api/v1/teams?workspace={}", a.id), &a.owner)
        .await;
    assert_eq!(t["teams"][0]["name"], "Engineering", "{t}");
    // A read request gets nothing.
    pinger.send(&ClientMsg::Ping(2)).await;
    pinger.assert_cut_off().await;
    // Changes made afterwards are not pushed to it.
    let (s, j) = two
        .post(
            &format!("/api/v1/issues?workspace={}", a.id),
            &a.owner,
            json!({"team": "ENG", "title": "After revocation", "workspace": a.id}),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(titles(&two, &a).await, ["After revocation"]);
    reader.assert_cut_off().await;
}

/// Each agent has its own name (TRK-201): given when it is made, changed by an admin, and shown on
/// its work, in the member list and beside its keys.
#[sqlx::test(migrations = "../../migrations")]
async fn agents_are_named_and_renamed(pool: PgPool) {
    let srv = replica(pool, Arc::new(MemoryBus::new())).await;
    let a = acme(&srv).await;
    let agents = format!("/workspaces/{}/agents", a.id);
    let mut made = vec![];
    for name in ["  HomeControl App ", "AwMesh"] {
        let (s, ag) = srv
            .post(
                &agents,
                &a.owner,
                json!({"name": name, "team_ids": [a.team]}),
            )
            .await;
        assert_eq!(s, 200, "{ag}");
        made.push(ag);
    }
    assert_eq!(made[0]["name"], "HomeControl App", "trimmed");
    let (home, mesh) = (text(&made[0]["token"]), text(&made[1]["token"]));
    let home_id = text(&made[0]["agent_id"]);
    assert_ne!(made[0]["agent_id"], made[1]["agent_id"], "two agents");
    for bad in ["   ", &"x".repeat(61)] {
        let (s, _) = srv
            .post(
                &agents,
                &a.owner,
                json!({"name": bad, "team_ids": [a.team]}),
            )
            .await;
        assert_eq!(s, 400, "{bad:?}");
    }

    // Each writes under its own name.
    for (token, title) in [(&home, "Lights"), (&mesh, "Mesh")] {
        let (s, j) = srv
            .post(
                "/api/v1/issues",
                token,
                json!({"team": "ENG", "title": title}),
            )
            .await;
        assert_eq!(s, 200, "{j}");
        let id = text(&j["identifier"]);
        let (s, j) = srv
            .post(
                &format!("/api/v1/issues/{id}/comments"),
                token,
                json!({"body": "on it"}),
            )
            .await;
        assert_eq!(s, 200, "{j}");
    }
    let author = |id: &'static str| {
        let srv = srv.clone();
        let owner = a.owner.clone();
        async move {
            let (_, j) = srv
                .get(&format!("/api/v1/issues/{id}?workspace={}", a.id), &owner)
                .await;
            j["comments"][0]["author"].clone()
        }
    };
    assert_eq!(author("ENG-1").await, "HomeControl App");
    assert_eq!(author("ENG-2").await, "AwMesh");

    // An admin renames one; its past comments and the member list follow.
    let rename = format!("{agents}/{home_id}");
    let call = async |path: &str, tok: &str, name: &str| {
        srv.call(
            reqwest::Method::PATCH,
            path,
            Some(tok),
            Some(json!({ "name": name })),
        )
        .await
    };
    let (s, j) = call(&rename, &a.owner, " Home Control ").await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["name"], "Home Control");
    assert_eq!(author("ENG-1").await, "Home Control");
    let (_, members) = srv
        .get(&format!("/api/v1/members?workspace={}", a.id), &a.owner)
        .await;
    assert!(members.to_string().contains("Home Control"), "{members}");
    assert!(
        !members.to_string().contains("HomeControl App"),
        "{members}"
    );

    // The token list names each key's agent, as renamed.
    let (_, l) = srv
        .get(&format!("/workspaces/{}/tokens", a.id), &a.owner)
        .await;
    let names: Vec<&J> = list(&l, "tokens")
        .iter()
        .map(|t| &t["agent_name"])
        .collect();
    assert!(names.contains(&&json!("Home Control")), "{l}");
    assert!(names.contains(&&json!("AwMesh")), "{l}");
    let pat = srv
        .post(
            &format!("/workspaces/{}/tokens", a.id),
            &a.owner,
            json!({"name": "cli"}),
        )
        .await;
    assert_eq!(pat.0, 200);
    let (_, l) = srv
        .get(&format!("/workspaces/{}/tokens", a.id), &a.owner)
        .await;
    let cli = list(&l, "tokens")
        .iter()
        .find(|t| t["name"] == "cli")
        .cloned()
        .unwrap();
    assert!(
        cli["agent_name"].is_null() && cli["agent_id"].is_null(),
        "{cli}"
    );

    // Refused: an empty name, a person, an unknown id, a member who is not an admin, the agent
    // itself.
    assert_eq!(call(&rename, &a.owner, "  ").await.0, 400);
    let me = srv.get("/me", &a.owner).await.1;
    let person = format!("{agents}/{}", text(&me["id"]));
    assert_eq!(call(&person, &a.owner, "Bot").await.0, 404, "{me}");
    let unknown = format!("{agents}/{}", Uuid::now_v7());
    assert_eq!(call(&unknown, &a.owner, "Bot").await.0, 404);
    let member = join(&srv, &a, "mel@example.com", ROLE_MEMBER).await;
    assert_eq!(call(&rename, &member, "Mel's").await.0, 403);
    assert_eq!(call(&rename, &home, "Me").await.0, 403);
    assert_eq!(author("ENG-1").await, "Home Control");
}

/// A key that may only comment is not a key that may read the workspace.
#[sqlx::test(migrations = "../../migrations")]
async fn a_key_without_the_read_scope_reads_nothing(pool: PgPool) {
    let srv = replica(pool, Arc::new(MemoryBus::new())).await;
    let a = acme(&srv).await;
    let (s, agent) = srv
        .post(
            &format!("/workspaces/{}/agents", a.id),
            &a.owner,
            json!({"name": "commenter", "team_ids": [a.team], "scopes": "comment"}),
        )
        .await;
    assert_eq!(s, 200, "{agent}");
    let key = agent["token"].as_str().unwrap().to_string();
    let (s, _) = srv.get("/api/v1/teams", &key).await;
    assert_eq!(s, 403, "the public API");
    for path in ["/sync/range?from=0&to=10"] {
        let (s, _) = srv.get(&format!("{path}&workspace={}", a.id), &key).await;
        assert_eq!(s, 403, "{path}");
    }
    let (s, _) = srv
        .get(&format!("/sync/bootstrap?workspace={}", a.id), &key)
        .await;
    assert_eq!(s, 403, "bootstrap");
    // The same person's session reads as before.
    let (s, _) = srv
        .get(&format!("/api/v1/teams?workspace={}", a.id), &a.owner)
        .await;
    assert_eq!(s, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn answers_carry_nosniff_and_the_sign_in_answers_no_other_site(pool: PgPool) {
    let srv = replica(pool, Arc::new(MemoryBus::new())).await;
    let ok = srv
        .http
        .get(format!("{}/healthz", srv.base))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.headers()["x-content-type-options"], "nosniff");
    // A page of another site may call the API with a token, but cannot ask for sign-in mails.
    let ask = |path: &str| {
        srv.http
            .request(reqwest::Method::OPTIONS, format!("{}{path}", srv.base))
            .header("origin", "https://elsewhere.example")
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "content-type")
            .send()
    };
    let api = ask("/api/v1/issues").await.unwrap();
    assert!(api.headers().contains_key("access-control-allow-origin"));
    let signin = ask("/auth/magic-link").await.unwrap();
    assert!(!signin.headers().contains_key("access-control-allow-origin"));
}
