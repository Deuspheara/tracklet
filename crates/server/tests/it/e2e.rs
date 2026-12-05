//! End-to-end: real axum server, real Postgres, in-memory bus, real WebSocket clients.
use bus::MemoryBus;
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

struct Srv {
    base: String,
    http: reqwest::Client,
}

async fn start(pool: PgPool) -> Srv {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    cfg.rate_limit_per_sec = 10_000.0;
    let st = state_from_pool(cfg, pool, Arc::new(MemoryBus::new()), None).unwrap();
    let app = router(st);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Srv {
        base: format!("http://{addr}"),
        http: reqwest::Client::new(),
    }
}

impl Srv {
    async fn post(&self, path: &str, tok: Option<&str>, body: J) -> (u16, J) {
        let mut r = self.http.post(format!("{}{path}", self.base)).json(&body);
        if let Some(t) = tok {
            r = r.bearer_auth(t);
        }
        let resp = r.send().await.unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
    }
    async fn get(&self, path: &str, tok: &str) -> (u16, J) {
        let resp = self
            .http
            .get(format!("{}{path}", self.base))
            .bearer_auth(tok)
            .send()
            .await
            .unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
    }
    async fn login(&self, email: &str) -> (String, Uuid) {
        let (s, j) = self
            .post("/auth/dev-login", None, json!({"email": email}))
            .await;
        assert_eq!(s, 200, "{j}");
        (
            j["session_token"].as_str().unwrap().to_string(),
            j["account_id"].as_str().unwrap().parse().unwrap(),
        )
    }
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Client {
    ws: Ws,
    codec: Codec,
}
impl Client {
    async fn connect(srv: &Srv, ws_id: Uuid, token: &str, last: i64) -> (Client, Vec<ServerMsg>) {
        let url = format!(
            "{}/sync/ws?workspace={ws_id}",
            srv.base.replace("http", "ws")
        );
        let (ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut c = Client {
            ws,
            codec: Codec::default(),
        };
        c.send(&ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: last,
            client_id: Uuid::now_v7(),
            token: token.into(),
        })
        .await;
        let mut msgs = vec![];
        loop {
            let m = c.recv().await;
            let done = matches!(m, ServerMsg::Live { .. } | ServerMsg::Reject { .. });
            msgs.push(m);
            if done {
                break;
            }
        }
        (c, msgs)
    }
    async fn send(&mut self, m: &ClientMsg) {
        self.ws
            .send(Message::Binary(self.codec.encode(m).unwrap().into()))
            .await
            .unwrap();
    }
    async fn recv(&mut self) -> ServerMsg {
        loop {
            match tokio::time::timeout(Duration::from_secs(5), self.ws.next())
                .await
                .expect("timeout")
                .expect("closed")
                .unwrap()
            {
                Message::Binary(b) => return self.codec.decode(&b).unwrap(),
                _ => continue,
            }
        }
    }
}

async fn boot_cursor(srv: &Srv, ws: Uuid, tok: &str) -> i64 {
    let bytes = srv
        .http
        .get(format!("{}/sync/bootstrap?workspace={ws}", srv.base))
        .bearer_auth(tok)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let mut buf = bytes.to_vec();
    let mut sid = 0;
    while let Some(f) = read_length_prefixed(&mut buf) {
        if let BootstrapFrame::Meta { sync_id, .. } =
            Codec::default().decode::<BootstrapFrame>(&f).unwrap()
        {
            sid = sync_id;
        }
    }
    sid
}

#[sqlx::test(migrations = "../../migrations")]
async fn full_flow(pool: PgPool) {
    let srv = start(pool).await;

    // auth + workspace + invitation
    let (alice, alice_id) = srv.login("alice@example.com").await;
    let (bob, bob_id) = srv.login("bob@example.com").await;
    let (s, _) = srv.get("/me", "bogus").await;
    assert_eq!(s, 401);
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let (s, _) = srv
        .post(
            "/workspaces",
            Some(&bob),
            json!({"name": "X", "slug": "acme"}),
        )
        .await;
    assert_eq!(s, 409, "slug conflict");
    // bob is not a member yet
    let (mut c_bob_denied, msgs) = Client::connect(&srv, ws_id, &bob, 5).await;
    assert!(matches!(
        msgs.last(),
        Some(ServerMsg::Reject {
            reason: RejectReason::Unauthorized,
            ..
        })
    ));
    let _ = c_bob_denied.ws.close(None).await;
    let (s, inv) = srv
        .post(
            &format!("/workspaces/{ws_id}/invitations"),
            Some(&alice),
            json!({"email": "bob@example.com", "role": 1, "team_id": team}),
        )
        .await;
    assert_eq!(s, 200, "{inv}");
    let (s, _) = srv
        .post(
            "/invitations/accept",
            Some(&bob),
            json!({"token": inv["token"]}),
        )
        .await;
    assert_eq!(s, 200);

    // two websocket clients; handshake and catch-up
    let (mut ca, msgs) =
        Client::connect(&srv, ws_id, &alice, boot_cursor(&srv, ws_id, &alice).await).await;
    let welcome = msgs
        .iter()
        .find_map(|m| {
            if let ServerMsg::Welcome { sync_groups, .. } = m {
                Some(sync_groups.clone())
            } else {
                None
            }
        })
        .expect("welcome");
    assert!(welcome.contains(&team));
    let cursor = msgs
        .iter()
        .find_map(|m| {
            if let ServerMsg::Live { sync_id } = m {
                Some(*sync_id)
            } else {
                None
            }
        })
        .unwrap();
    let (mut cb, _) = Client::connect(&srv, ws_id, &bob, cursor).await;
    // a client with no history is told to bootstrap
    let (_, msgs0) = Client::connect(&srv, ws_id, &bob, 0).await;
    assert!(matches!(
        msgs0.last(),
        Some(ServerMsg::Reject {
            reason: RejectReason::NeedBootstrap,
            ..
        })
    ));

    // alice creates an issue; bob sees it live; ack arrives for alice
    let states = srv
        .get(&format!("/api/v1/teams?workspace={ws_id}"), &alice)
        .await
        .1;
    let todo: Uuid = states["teams"][0]["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Todo")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let issue_id = Uuid::now_v7();
    let issue = Issue {
        id: issue_id,
        team_id: team,
        number: 0,
        title: "Realtime works".into(),
        description: LoroBytes::default(),
        state_id: todo,
        priority: 1,
        assignee_id: Some(bob_id),
        delegate_agent_id: None,
        label_ids: vec![],
        estimate: None,
        due_date: None,
        parent_id: None,
        project_id: None,
        cycle_id: None,
        sort_key: fracindex::first(),
        creator_id: alice_id,
        created_at: 1,
        archived_at: None,
    };
    let tx_id = Uuid::now_v7();
    ca.send(&ClientMsg::Tx(Transaction {
        tx_id,
        ops: vec![Op::Insert {
            model: ModelKind::Issue,
            id: issue_id,
            fields: issue.to_fields(),
        }],
        client_ts: 0,
    }))
    .await;
    let ack = ca.recv().await;
    assert!(
        matches!(ack, ServerMsg::Ack { tx_id: t, .. } if t == tx_id),
        "{ack:?}"
    );
    let delta = loop {
        if let ServerMsg::Delta(p) = cb.recv().await
            && p.actions.iter().any(|a| a.model_id == issue_id)
        {
            break p;
        }
    };
    let ins = delta
        .actions
        .iter()
        .find(|a| a.model_id == issue_id)
        .unwrap();
    assert_eq!(
        ins.data.get("number"),
        Some(&Value::Int(1)),
        "server assigned the number"
    );
    assert!(
        delta
            .actions
            .iter()
            .any(|a| a.model == ModelKind::Notification && a.groups == vec![bob_id]),
        "bob is notified of the assignment"
    );
    // alice must not receive bob's private notification
    let da = loop {
        if let ServerMsg::Delta(p) = ca.recv().await {
            break p;
        }
    };
    assert!(
        da.actions
            .iter()
            .all(|a| a.model != ModelKind::Notification),
        "private notification filtered for alice"
    );

    // ephemeral presence reaches the other client, not the sender
    cb.send(&ClientMsg::Presence(Presence {
        user_id: bob_id,
        issue_id: Some(issue_id),
        typing: true,
        cursor: None,
    }))
    .await;
    loop {
        if let ServerMsg::Presence(p) = ca.recv().await {
            assert_eq!(p.user_id, bob_id);
            break;
        }
    }

    // streaming bootstrap: priority order, Meta last, counts consistent
    let bytes = srv
        .http
        .get(format!("{}/sync/bootstrap?workspace={ws_id}", srv.base))
        .bearer_auth(&bob)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let mut buf = bytes.to_vec();
    let (mut rows, mut meta) = (0u64, None);
    while let Some(f) = read_length_prefixed(&mut buf) {
        match Codec::default().decode::<BootstrapFrame>(&f).unwrap() {
            BootstrapFrame::Rows(r) => rows += r.len() as u64,
            m @ BootstrapFrame::Meta { .. } => meta = Some(m),
        }
    }
    let Some(BootstrapFrame::Meta { total, sync_id, .. }) = meta else {
        panic!("no meta frame")
    };
    assert_eq!(total, rows);
    assert!(sync_id >= cursor);

    // range (gap repair) and batch (lazy load)
    let r = srv
        .http
        .get(format!(
            "{}/sync/range?workspace={ws_id}&from={cursor}&to={sync_id}",
            srv.base
        ))
        .bearer_auth(&bob)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let mut buf = r.bytes().await.unwrap().to_vec();
    assert!(read_length_prefixed(&mut buf).is_some());
    let req = BatchRequest {
        keys: vec![BatchKey {
            model: ModelKind::Issue,
            index_key: "assignee_id".into(),
            value: bob_id,
        }],
    };
    let resp = srv
        .http
        .post(format!("{}/sync/batch?workspace={ws_id}", srv.base))
        .bearer_auth(&bob)
        .body(Codec::default().encode(&req).unwrap())
        .send()
        .await
        .unwrap();
    let br: BatchResponse = Codec::default()
        .decode(&resp.bytes().await.unwrap())
        .unwrap();
    assert_eq!(br.rows.len(), 1);

    // reconnect resumes from the cursor (no re-download)
    let (_, msgs) = Client::connect(&srv, ws_id, &bob, cursor).await;
    let _ = &msgs;
    let n: usize = msgs
        .iter()
        .map(|m| {
            if let ServerMsg::Delta(p) = m {
                p.actions.len()
            } else {
                0
            }
        })
        .sum();
    assert!(n >= 2, "missed actions replayed from the log");

    // agents: scoped token, delegation, MCP-style REST flow, history shows the agent
    let (s, ag) = srv
        .post(
            &format!("/workspaces/{ws_id}/agents"),
            Some(&alice),
            json!({"name": "triage-bot", "team_ids": [team]}),
        )
        .await;
    assert_eq!(s, 200, "{ag}");
    let (agent_tok, agent_id) = (
        ag["token"].as_str().unwrap().to_string(),
        ag["agent_id"].as_str().unwrap().to_string(),
    );
    let (s, created) = srv.post("/api/v1/issues", Some(&agent_tok), json!({"team": "ENG", "title": "From the agent", "delegate_agent_id": agent_id, "priority": 2})).await;
    assert_eq!(s, 200, "{created}");
    assert_eq!(created["identifier"], "ENG-2");
    let (_, del) = srv.get("/api/v1/me/delegated", &agent_tok).await;
    assert_eq!(del["issues"].as_array().unwrap().len(), 1);
    let (s, moved) = srv
        .post(
            "/api/v1/issues/ENG-2/state",
            Some(&agent_tok),
            json!({"state": "In Progress"}),
        )
        .await;
    assert_eq!(s, 200, "{moved}");
    assert_eq!(moved["state"]["name"], "In Progress");
    let (s, _) = srv
        .post(
            "/api/v1/issues/ENG-2/comments",
            Some(&agent_tok),
            json!({"body": "On it"}),
        )
        .await;
    assert_eq!(s, 200);
    let (s, got) = srv.get("/api/v1/issues/ENG-2", &agent_tok).await;
    assert_eq!(s, 200);
    assert_eq!(got["comments"][0]["body"], "On it");
    let (_, found) = srv.get("/api/v1/issues?q=realtime", &agent_tok).await;
    assert_eq!(found["issues"].as_array().unwrap().len(), 1);
    // agent token cannot act in another workspace, nor mint tokens/invite
    let (s, _) = srv
        .post(
            &format!("/workspaces/{ws_id}/invitations"),
            Some(&agent_tok),
            json!({"email": "x@example.com"}),
        )
        .await;
    assert_eq!(s, 403);
    // read-only agent cannot write
    let (_, ro) = srv
        .post(
            &format!("/workspaces/{ws_id}/agents"),
            Some(&alice),
            json!({"name": "reader", "team_ids": [team], "scopes": "read"}),
        )
        .await;
    let (s, _) = srv
        .post(
            "/api/v1/issues",
            Some(ro["token"].as_str().unwrap()),
            json!({"team": "ENG", "title": "nope"}),
        )
        .await;
    assert_eq!(s, 422);
    // the agent's change is visible live on the socket, attributed to the agent
    let mut seen_agent_action = false;
    for _ in 0..40 {
        match tokio::time::timeout(Duration::from_millis(500), ca.recv()).await {
            Ok(ServerMsg::Delta(p)) => {
                if p.actions.iter().any(|a| {
                    a.actor_id.to_string() == agent_id && a.model == ModelKind::IssueHistory
                }) {
                    seen_agent_action = true;
                    break;
                }
            }
            _ => continue,
        }
    }
    assert!(seen_agent_action, "agent activity streamed to humans");
}

/// Rows of a streaming bootstrap fetched with `schema` appended to the query ("" = none).
async fn bootstrap_rows(srv: &Srv, ws: Uuid, tok: &str, schema: &str) -> (u16, Vec<Row>) {
    let resp = srv
        .http
        .get(format!(
            "{}/sync/bootstrap?workspace={ws}{schema}",
            srv.base
        ))
        .bearer_auth(tok)
        .send()
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let mut buf = resp.bytes().await.unwrap().to_vec();
    let mut rows = vec![];
    while status == 200
        && let Some(f) = read_length_prefixed(&mut buf)
    {
        match Codec::default().decode::<BootstrapFrame>(&f).unwrap() {
            BootstrapFrame::Rows(r) => rows.extend(r),
            BootstrapFrame::Meta { total, .. } => assert_eq!(total, rows.len() as u64),
        }
    }
    (status, rows)
}

#[sqlx::test(migrations = "../../migrations")]
async fn http_sync_sends_reactions_only_to_clients_that_know_them(pool: PgPool) {
    let srv = start(pool).await;
    let (alice, _) = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let current = format!("&schema={SCHEMA_HASH}");
    let (_, rows) = bootstrap_rows(&srv, ws_id, &alice, &current).await;
    let state = rows
        .iter()
        .find(|r| r.model == ModelKind::WorkflowState)
        .unwrap();
    let team = state.id_field("team_id").unwrap();
    let me = rows.iter().find(|r| r.model == ModelKind::User).unwrap().id;
    let issue = Uuid::now_v7();
    let reaction = Reaction {
        id: reaction_id(me, issue, None, "👍"),
        team_id: team,
        issue_id: issue,
        comment_id: None,
        user_id: me,
        emoji: "👍".into(),
        created_at: 0,
    };
    let cursor = boot_cursor(&srv, ws_id, &alice).await;
    let (mut client, _) = Client::connect(&srv, ws_id, &alice, cursor).await;
    let fields = sync_server::testkit::new_issue_fields(team, state.id, me, "react", "a0");
    client
        .send(&ClientMsg::Tx(Transaction {
            tx_id: Uuid::now_v7(),
            ops: vec![
                Op::Insert {
                    model: ModelKind::Issue,
                    id: issue,
                    fields,
                },
                Op::Insert {
                    model: ModelKind::Reaction,
                    id: reaction.id,
                    fields: reaction.to_fields(),
                },
            ],
            client_ts: 0,
        }))
        .await;
    loop {
        match client.recv().await {
            ServerMsg::Ack { .. } => break,
            ServerMsg::Nack { error, .. } => panic!("{error}"),
            _ => {}
        }
    }
    let reactions = |rows: &[Row]| {
        rows.iter()
            .filter(|r| r.model == ModelKind::Reaction)
            .count()
    };
    let (_, rows) = bootstrap_rows(&srv, ws_id, &alice, &current).await;
    assert_eq!(reactions(&rows), 1);
    for older in [
        String::new(),
        format!("&schema={}", ClientSchema::LEGACY.hash()),
    ] {
        let (s, rows) = bootstrap_rows(&srv, ws_id, &alice, &older).await;
        assert_eq!((s, reactions(&rows)), (200, 0), "{older}");
        assert!(rows.iter().any(|r| r.id == issue));
        let r = srv
            .http
            .get(format!(
                "{}/sync/range?workspace={ws_id}&from={cursor}&to={}{older}",
                srv.base,
                cursor + 1
            ))
            .bearer_auth(&alice)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
    }
    assert_eq!(
        bootstrap_rows(&srv, ws_id, &alice, "&schema=1").await.0,
        409
    );
}

/// Invite `email` and return the code of the `tracklet://invite/<code>` link.
async fn invite_code(srv: &Srv, ws: Uuid, admin: &str, email: &str, team: Uuid) -> String {
    let (s, j) = srv
        .post(
            &format!("/workspaces/{ws}/invitations"),
            Some(admin),
            json!({"email": email, "role": ROLE_MEMBER, "team_id": team}),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    j["token"].as_str().expect("dev token").to_string()
}

async fn accept(srv: &Srv, tok: &str, code: &str) -> (u16, J) {
    srv.post("/invitations/accept", Some(tok), json!({ "token": code }))
        .await
}

/// The whole path of an invitation link: a new account without a workspace joins with the code,
/// then an existing member accepts a second one that adds a team.
#[sqlx::test(migrations = "../../migrations")]
async fn accepting_an_invite_code_joins_the_workspace(pool: PgPool) {
    let srv = start(pool).await;
    let (alice, _) = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let code = invite_code(&srv, ws_id, &alice, "Carol@example.com", team).await;
    assert!(code.starts_with("inv_"), "the app only takes such codes");

    // Someone else holding the link cannot use it, and does not use it up.
    let (mallory, _) = srv.login("mallory@example.com").await;
    let (s, j) = accept(&srv, &mallory, &code).await;
    assert_eq!(s, 403, "{j}");

    let (carol, carol_id) = srv.login("carol@example.com").await;
    let (_, me) = srv.get("/me", &carol).await;
    assert_eq!(me["workspaces"], json!([]), "no workspace yet");
    let (s, j) = accept(&srv, &carol, &code).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["workspace_id"], json!(ws_id));
    let (_, me) = srv.get("/me", &carol).await;
    assert_eq!(me["workspaces"][0]["id"], json!(ws_id));
    let (s, rows) = bootstrap_rows(&srv, ws_id, &carol, &format!("&schema={SCHEMA_HASH}")).await;
    assert_eq!(s, 200);
    let teams = |rows: &[Row]| -> Vec<Uuid> {
        rows.iter()
            .filter(|r| r.model == ModelKind::Team)
            .map(|r| r.id)
            .collect()
    };
    assert_eq!(teams(&rows), vec![team]);
    // A code works once.
    assert_eq!(accept(&srv, &carol, &code).await.0, 400);

    // A second team, then a new invitation for someone who is already a member.
    let design = Uuid::now_v7();
    let cursor = boot_cursor(&srv, ws_id, &alice).await;
    let (mut ca, _) = Client::connect(&srv, ws_id, &alice, cursor).await;
    ca.send(&ClientMsg::Tx(Transaction {
        tx_id: Uuid::now_v7(),
        ops: sync_server::default_team_ops(design, "Design", "DES", 0, &[]),
        client_ts: 0,
    }))
    .await;
    loop {
        match ca.recv().await {
            ServerMsg::Ack { .. } => break,
            ServerMsg::Nack { error, .. } => panic!("{error}"),
            _ => {}
        }
    }
    let again = invite_code(&srv, ws_id, &alice, "carol@example.com", design).await;
    let (s, j) = accept(&srv, &carol, &again).await;
    assert_eq!(s, 200, "{j}");
    let (_, rows) = bootstrap_rows(&srv, ws_id, &carol, &format!("&schema={SCHEMA_HASH}")).await;
    let mut got = teams(&rows);
    got.sort();
    let mut want = vec![team, design];
    want.sort();
    assert_eq!(got, want);
    let workspace_memberships = rows
        .iter()
        .filter(|r| r.model == ModelKind::Membership)
        .filter(|r| r.id_field("user_id") == Some(carol_id) && r.id_field("team_id").is_none())
        .count();
    assert_eq!(workspace_memberships, 1);
}
