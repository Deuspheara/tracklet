//! Attachments: upload/download round trip against the real object store (MinIO/RustFS from
//! `docker compose up minio`), authorisation, limits, and links that die with the token that
//! asked for them. The transfers send no `Authorization` header, like the desktop. Skips when
//! the store is down.
use bus::MemoryBus;
use model::*;
use protocol::*;
use serde_json::{Value as J, json};
use server::{
    AppState,
    billing::{BillingConfig, STORAGE_FULL},
    config::{Config, S3Config},
    router, state_from_pool,
};
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::{AuthCtx, Store};
use uuid::Uuid;

pub(crate) struct Srv {
    pub(crate) base: String,
    pub(crate) http: reqwest::Client,
    pub(crate) st: AppState,
}

fn s3_cfg() -> S3Config {
    let var = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    S3Config {
        endpoint: var("S3_ENDPOINT", "http://localhost:9000"),
        access_key: var("S3_ACCESS_KEY", "minioadmin"),
        secret_key: var("S3_SECRET_KEY", "minioadmin"),
        bucket: var("S3_BUCKET", "tracklet"),
    }
}

async fn start(pool: PgPool) -> Option<Srv> {
    start_with(pool, |_| {}).await
}

pub(crate) async fn start_with(pool: PgPool, tweak: impl FnOnce(&mut Config)) -> Option<Srv> {
    let s3 = s3_cfg();
    let addr = s3.endpoint.trim_start_matches("http://").to_string();
    if tokio::net::TcpStream::connect(&addr).await.is_err() {
        eprintln!("object store at {addr} is down; skipping");
        return None;
    }
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = Some(s3);
    cfg.rate_limit_per_sec = 10_000.0;
    tweak(&mut cfg);
    let st = state_from_pool(cfg, pool, Arc::new(MemoryBus::new()), None).unwrap();
    let app = router(st.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Some(Srv {
        base: format!("http://{addr}"),
        http: reqwest::Client::new(),
        st,
    })
}

impl Srv {
    pub(crate) async fn post(&self, path: &str, tok: Option<&str>, body: J) -> (u16, J) {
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
    pub(crate) async fn login(&self, email: &str) -> (String, Uuid) {
        let (s, j) = self
            .post("/auth/dev-login", None, json!({"email": email}))
            .await;
        assert_eq!(s, 200, "{j}");
        (
            j["session_token"].as_str().unwrap().to_string(),
            j["account_id"].as_str().unwrap().parse().unwrap(),
        )
    }
    /// Insert an Attachment row through the real mutation pipeline, as `user`.
    pub(crate) async fn insert_attachment(
        &self,
        ws: Uuid,
        user: Uuid,
        team: Uuid,
        issue: Uuid,
        key: &str,
        size: i64,
    ) -> Uuid {
        let id = Uuid::now_v7();
        let a = Attachment {
            id,
            team_id: team,
            issue_id: issue,
            filename: "pixel.png".into(),
            size,
            content_type: "image/png".into(),
            s3_key: key.into(),
            creator_id: user,
            created_at: 1,
        };
        let ctx = AuthCtx {
            user_id: user,
            workspace_id: ws,
            scopes: sync_server::Scopes::FULL,
            system: false,
            token: None,
        };
        let r = self
            .st
            .engine
            .mutate(
                &ctx,
                sync_server::testkit::tx(vec![Op::Insert {
                    model: ModelKind::Attachment,
                    id,
                    fields: a.to_fields(),
                }]),
            )
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        id
    }
}

pub(crate) fn presign_body(ws: Uuid, issue: Uuid, name: &str, size: i64, ct: &str) -> J {
    json!({"workspace": ws, "issue_id": issue, "filename": name, "size": size, "content_type": ct})
}

#[sqlx::test(migrations = "../../migrations")]
async fn upload_round_trip_and_authz(pool: PgPool) {
    let Some(srv) = start(pool).await else { return };
    let (alice, alice_id) = srv.login("alice@example.com").await;
    let (bob, _) = srv.login("bob@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme-att", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let (s, issue) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "Has a file"}),
        )
        .await;
    assert_eq!(s, 200, "{issue}");
    let issue_id: Uuid = issue["id"].as_str().unwrap().parse().unwrap();

    // unauthenticated, outsider
    let (s, _) = srv
        .post(
            "/api/attachments/presign",
            None,
            presign_body(ws_id, issue_id, "a.png", 10, "image/png"),
        )
        .await;
    assert_eq!(s, 401);
    let (s, _) = srv
        .post(
            "/api/attachments/presign",
            Some(&bob),
            presign_body(ws_id, issue_id, "a.png", 10, "image/png"),
        )
        .await;
    assert_eq!(s, 403, "non-member");

    // limits and allow-list
    for (size, ct, want) in [
        (0, "image/png", 400),
        (26 * 1024 * 1024, "image/png", 413),
        (10, "text/html", 415),
        (10, "image/svg+xml", 415),
    ] {
        let (s, j) = srv
            .post(
                "/api/attachments/presign",
                Some(&alice),
                presign_body(ws_id, issue_id, "x", size, ct),
            )
            .await;
        assert_eq!(s, want, "{size} {ct}: {j}");
    }
    let (s, _) = srv
        .post(
            "/api/attachments/presign",
            Some(&alice),
            presign_body(ws_id, Uuid::now_v7(), "a.png", 10, "image/png"),
        )
        .await;
    assert_eq!(s, 404, "unknown issue");

    // a name that is a path, or hidden, gets no upload link
    for name in ["../a.png", "a/b.png", "a\\b.png", ".env", "a\nb.png", ""] {
        let (s, j) = srv
            .post(
                "/api/attachments/presign",
                Some(&alice),
                presign_body(ws_id, issue_id, name, 10, "image/png"),
            )
            .await;
        assert_eq!(s, 400, "{name:?}: {j}");
    }

    // real upload
    let bytes: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
    let (s, p) = srv
        .post(
            "/api/attachments/presign",
            Some(&alice),
            presign_body(
                ws_id,
                issue_id,
                "sneaky name (1).png",
                bytes.len() as i64,
                "image/png",
            ),
        )
        .await;
    assert_eq!(s, 200, "{p}");
    let key = p["s3_key"].as_str().unwrap().to_string();
    assert!(
        key.starts_with(&format!("attachments/{ws_id}/{issue_id}/"))
            && key.ends_with("-sneaky_name__1_.png"),
        "{key}"
    );
    let put = srv
        .http
        .put(p["url"].as_str().unwrap())
        .header("content-type", "image/png")
        .body(bytes.clone())
        .send()
        .await
        .unwrap();
    assert!(put.status().is_success(), "PUT {}", put.status());
    let att = srv
        .insert_attachment(ws_id, alice_id, team, issue_id, &key, bytes.len() as i64)
        .await;

    // download through a signed link
    let (s, u) = srv
        .get(
            &format!("/api/attachments/{att}/url?workspace={ws_id}"),
            &alice,
        )
        .await;
    assert_eq!(s, 200, "{u}");
    assert_eq!(u["expires_in"], 300);
    let got = srv
        .http
        .get(u["url"].as_str().unwrap())
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(got.to_vec(), bytes);

    // the agent API returns the content itself
    let (s, read) = srv
        .get(
            &format!("/api/v1/attachments/{att}?workspace={ws_id}"),
            &alice,
        )
        .await;
    assert_eq!(s, 200, "{read}");
    let encoded = read["base64"].as_str().expect("binary content");
    let decoded = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded);
    assert_eq!(decoded.unwrap(), bytes);
    let (s, _) = srv
        .get(
            &format!("/api/v1/attachments/{att}?workspace={ws_id}"),
            &bob,
        )
        .await;
    assert_eq!(s, 403);

    // marking the issue a duplicate lists the file on the original, still readable
    let (s, original) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "The original"}),
        )
        .await;
    assert_eq!(s, 200, "{original}");
    let original: Uuid = original["id"].as_str().unwrap().parse().unwrap();
    let mark = Uuid::now_v7();
    let relation = IssueRelation {
        id: mark,
        team_id: team,
        issue_id,
        related_issue_id: original,
        kind: RELATION_DUPLICATE,
    };
    let ctx = AuthCtx {
        user_id: alice_id,
        workspace_id: ws_id,
        scopes: sync_server::Scopes::FULL,
        system: false,
        token: None,
    };
    let op = Op::Insert {
        model: ModelKind::IssueRelation,
        id: mark,
        fields: relation.to_fields(),
    };
    srv.st
        .engine
        .mutate(&ctx, sync_server::testkit::tx(vec![op]))
        .await
        .unwrap();
    let row = srv
        .st
        .store
        .get(ws_id, ModelKind::Attachment, att)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.id_field("issue_id"), Some(original));
    let (s, moved) = srv
        .get(
            &format!("/api/attachments/{att}/url?workspace={ws_id}"),
            &alice,
        )
        .await;
    assert_eq!(s, 200, "{moved}");

    // outsiders cannot read
    let (s, _) = srv
        .get(
            &format!("/api/attachments/{att}/url?workspace={ws_id}"),
            &bob,
        )
        .await;
    assert_eq!(s, 403);
    let (s, _) = srv
        .get(
            &format!("/api/attachments/{att}/url?workspace={ws_id}"),
            "bogus",
        )
        .await;
    assert_eq!(s, 401);

    // a forged row pointing outside the workspace/issue prefix is not served
    let forged = srv
        .insert_attachment(
            ws_id,
            alice_id,
            team,
            issue_id,
            "snapshots/other/secret.bin",
            1,
        )
        .await;
    let (s, _) = srv
        .get(
            &format!("/api/attachments/{forged}/url?workspace={ws_id}"),
            &alice,
        )
        .await;
    assert_eq!(s, 404);
}

#[sqlx::test(migrations = "../../migrations")]
async fn member_outside_team_is_denied(pool: PgPool) {
    let Some(srv) = start(pool).await else { return };
    let (alice, alice_id) = srv.login("alice@example.com").await;
    let (bob, _) = srv.login("bob@example.com").await;
    let (_, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme-att2", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let (_, issue) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "T"}),
        )
        .await;
    let issue_id: Uuid = issue["id"].as_str().unwrap().parse().unwrap();
    // Bob joins the workspace without any team.
    let (s, inv) = srv
        .post(
            &format!("/workspaces/{ws_id}/invitations"),
            Some(&alice),
            json!({"email": "bob@example.com", "role": 1}),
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
    let (s, j) = srv
        .post(
            "/api/attachments/presign",
            Some(&bob),
            presign_body(ws_id, issue_id, "a.png", 10, "image/png"),
        )
        .await;
    assert_eq!(s, 404, "{j}");
    let att = srv
        .insert_attachment(
            ws_id,
            alice_id,
            team,
            issue_id,
            &format!("attachments/{ws_id}/{issue_id}/x-a.png"),
            1,
        )
        .await;
    let (s, _) = srv
        .get(
            &format!("/api/attachments/{att}/url?workspace={ws_id}"),
            &bob,
        )
        .await;
    assert_eq!(s, 404);

    // Joining the team opens it; a link taken then dies when he leaves.
    let membership = Uuid::now_v7();
    let bob_id = srv.st.authenticate(&bob).await.unwrap().account_id;
    let owner = sync_server::testkit::system_ctx(ws_id, alice_id);
    let join = Op::Insert {
        model: ModelKind::Membership,
        id: membership,
        fields: Membership {
            id: membership,
            user_id: bob_id,
            team_id: Some(team),
            role: ROLE_MEMBER,
        }
        .to_fields(),
    };
    let leave = Op::Delete {
        model: ModelKind::Membership,
        id: membership,
    };
    let tx = sync_server::testkit::tx;
    srv.st.engine.mutate(&owner, tx(vec![join])).await.unwrap();
    let (s, u) = srv
        .get(
            &format!("/api/attachments/{att}/url?workspace={ws_id}"),
            &bob,
        )
        .await;
    assert_eq!(s, 200, "{u}");
    let link = u["url"].as_str().unwrap();
    srv.st.engine.mutate(&owner, tx(vec![leave])).await.unwrap();
    let status = srv.http.get(link).send().await.unwrap().status();
    assert_eq!(status.as_u16(), 404);
}

/// A workspace with one issue; `alice` owns it.
struct Seeded {
    alice: String,
    ws: Uuid,
    issue: Uuid,
}

async fn seeded(srv: &Srv, slug: &str) -> Seeded {
    let (alice, _) = srv.login("alice@example.com").await;
    let (_, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": slug, "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let (_, issue) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "T"}),
        )
        .await;
    Seeded {
        issue: issue["id"].as_str().unwrap().parse().unwrap(),
        alice,
        ws: ws_id,
    }
}

impl Srv {
    /// An upload link for a `size`-byte PNG: `(url, key)`.
    async fn upload_link(&self, s: &Seeded, token: &str, size: usize) -> (String, String) {
        let body = presign_body(s.ws, s.issue, "a.png", size as i64, "image/png");
        let (status, p) = self
            .post("/api/attachments/presign", Some(token), body)
            .await;
        assert_eq!(status, 200, "{p}");
        let field = |k: &str| p[k].as_str().unwrap().to_string();
        (field("url"), field("s3_key"))
    }
    async fn put(&self, url: &str, content_type: &str, bytes: &[u8]) -> u16 {
        self.http
            .put(url)
            .header("content-type", content_type)
            .body(bytes.to_vec())
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    }
    async fn fetch(&self, url: &str) -> (u16, Vec<u8>) {
        let r = self.http.get(url).send().await.unwrap();
        let status = r.status().as_u16();
        (status, r.bytes().await.unwrap().to_vec())
    }
    async fn download_link(&self, s: &Seeded, token: &str, id: Uuid) -> String {
        let path = format!("/api/attachments/{id}/url?workspace={}", s.ws);
        let (status, u) = self.get(&path, token).await;
        assert_eq!(status, 200, "{u}");
        u["url"].as_str().unwrap().to_string()
    }
    async fn user_of(&self, token: &str) -> Uuid {
        self.st.authenticate(token).await.unwrap().account_id
    }
    async fn team_of(&self, s: &Seeded) -> Uuid {
        let row = sync_server::Store::get(&self.st.store, s.ws, ModelKind::Issue, s.issue)
            .await
            .unwrap()
            .unwrap();
        row.id_field("team_id").unwrap()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn revoking_a_token_closes_the_links_it_was_given(pool: PgPool) {
    let Some(srv) = start(pool).await else { return };
    let s = seeded(&srv, "acme-revoke").await;
    let (status, t) = srv
        .post(
            &format!("/workspaces/{}/tokens", s.ws),
            Some(&s.alice),
            json!({"name": "cli", "scopes": "read write"}),
        )
        .await;
    assert_eq!(status, 200, "{t}");
    let token = t["token"].as_str().unwrap().to_string();
    let bytes = b"\x89PNG private".to_vec();

    let (upload, key) = srv.upload_link(&s, &token, bytes.len()).await;
    assert!(upload.starts_with(&srv.base), "links point here: {upload}");
    assert_eq!(srv.put(&upload, "image/png", &bytes).await, 200);
    let (user, team) = (srv.user_of(&s.alice).await, srv.team_of(&s).await);
    let id = srv
        .insert_attachment(s.ws, user, team, s.issue, &key, bytes.len() as i64)
        .await;
    let download = srv.download_link(&s, &token, id).await;
    assert!(download.starts_with(&srv.base), "{download}");
    assert_eq!(srv.fetch(&download).await, (200, bytes.clone()));

    // An unused upload link as well, then revoke.
    let (late, _) = srv.upload_link(&s, &token, 3).await;
    let (_, list) = srv
        .get(&format!("/workspaces/{}/tokens", s.ws), &s.alice)
        .await;
    let token_id = list["tokens"][0]["id"].as_str().unwrap().to_string();
    let gone = srv
        .http
        .delete(format!(
            "{}/workspaces/{}/tokens/{token_id}",
            srv.base, s.ws
        ))
        .bearer_auth(&s.alice)
        .send()
        .await
        .unwrap();
    assert!(gone.status().is_success(), "{}", gone.status());

    assert_eq!(srv.fetch(&download).await.0, 401);
    assert_eq!(srv.put(&late, "image/png", b"new").await, 401);
    assert_eq!(
        srv.put(&upload, "image/png", &bytes).await,
        401,
        "the stored file cannot be overwritten either"
    );
    // The owner's own links are unaffected.
    let own = srv.download_link(&s, &s.alice, id).await;
    assert_eq!(srv.fetch(&own).await, (200, bytes));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_link_allows_exactly_what_was_signed(pool: PgPool) {
    let Some(srv) = start(pool).await else { return };
    let s = seeded(&srv, "acme-signed").await;
    let bytes = vec![5u8; 64];
    let (upload, key) = srv.upload_link(&s, &s.alice, bytes.len()).await;
    assert_eq!(srv.put(&upload, "image/gif", &bytes).await, 400, "type");
    assert_eq!(srv.put(&upload, "image/png", &bytes[1..]).await, 400);
    assert_eq!(srv.put(&upload, "image/png", &[0; 65]).await, 400);
    for (from, to) in [
        ("size=64", "size=65"),
        ("type=image%2Fpng", "type=image%2Fgif"),
        ("key=attachments", "key=snapshots"),
        ("expires=", "expires=9"),
    ] {
        let forged = upload.replace(from, to);
        assert_ne!(forged, upload, "{from}");
        assert_eq!(srv.put(&forged, "image/png", &bytes).await, 401, "{to}");
    }
    assert_eq!(srv.put(&upload, "image/png", &bytes).await, 200);

    let (user, team) = (srv.user_of(&s.alice).await, srv.team_of(&s).await);
    let first = srv
        .insert_attachment(s.ws, user, team, s.issue, &key, 64)
        .await;
    let other = srv
        .insert_attachment(s.ws, user, team, s.issue, &key, 64)
        .await;
    let link = srv.download_link(&s, &s.alice, first).await;
    let moved = link.replace(&first.to_string(), &other.to_string());
    assert_eq!(srv.fetch(&moved).await.0, 401, "one attachment per link");
    let unsigned = link.split('?').next().unwrap();
    assert!(matches!(srv.fetch(unsigned).await.0, 400 | 401));

    // Served as a file, never as something a browser would run.
    let r = srv.http.get(&link).send().await.unwrap();
    let header = |k: &str| r.headers()[k].to_str().unwrap().to_string();
    assert_eq!(header("content-type"), "image/png");
    assert_eq!(header("content-length"), "64");
    assert_eq!(header("x-content-type-options"), "nosniff");
    assert!(header("content-disposition").starts_with("attachment;"));

    // An expired link is dead however it is signed.
    let a = srv.st.authenticate(&s.alice).await.unwrap();
    let old = server::attachment_links::Link::sign(&srv.st, &a, s.ws, 0, &format!("GET\n{first}"));
    let url = format!("{}/api/attachments/{first}/content?{old}", srv.base);
    assert_eq!(srv.fetch(&url).await.0, 401);

    // Deleting the row closes the link too.
    let ctx = AuthCtx {
        user_id: user,
        workspace_id: s.ws,
        scopes: sync_server::Scopes::FULL,
        system: false,
        token: None,
    };
    let delete = Op::Delete {
        model: ModelKind::Attachment,
        id: first,
    };
    srv.st
        .engine
        .mutate(&ctx, sync_server::testkit::tx(vec![delete]))
        .await
        .unwrap();
    assert_eq!(srv.fetch(&link).await.0, 404);
}

/// With billing on, an account stores what its quota allows and no more.
#[sqlx::test(migrations = "../../migrations")]
async fn uploads_stop_at_the_storage_quota(pool: PgPool) {
    let tweak = |c: &mut Config| {
        c.billing = BillingConfig::Mock { accounts: vec![] };
        c.quotas.free_storage_mb = 1;
    };
    let Some(srv) = start_with(pool.clone(), tweak).await else {
        return;
    };
    let (alice, _) = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme-quota", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let (s, issue) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "Has files"}),
        )
        .await;
    assert_eq!(s, 200, "{issue}");
    let issue_id: Uuid = issue["id"].as_str().unwrap().parse().unwrap();

    const SIZE: usize = 600 * 1024;
    let ask = |name: &str| presign_body(ws_id, issue_id, name, SIZE as i64, "image/png");
    // Two links are given while there is room for one file: the second upload is refused.
    let mut links = vec![];
    for name in ["a.png", "b.png"] {
        let (s, link) = srv
            .post("/api/attachments/presign", Some(&alice), ask(name))
            .await;
        assert_eq!(s, 200, "{link}");
        links.push(link["url"].as_str().unwrap().to_string());
    }
    let put = |url: String| {
        srv.http
            .put(url)
            .header("content-type", "image/png")
            .body(vec![0u8; SIZE])
            .send()
    };
    assert_eq!(put(links[0].clone()).await.unwrap().status(), 200);
    // The same link again counts once.
    assert_eq!(put(links[0].clone()).await.unwrap().status(), 200);
    let refused = put(links[1].clone()).await.unwrap();
    assert_eq!(refused.status(), 413);
    let refused: J = refused.json().await.unwrap();
    assert_eq!(refused["error"], STORAGE_FULL);
    let (s, j) = srv
        .post("/api/attachments/presign", Some(&alice), ask("c.png"))
        .await;
    assert_eq!((s, j["error"].as_str()), (413, Some(STORAGE_FULL)));
    let stored: i64 = sqlx::query_scalar("SELECT sum(size)::bigint FROM storage_files")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, SIZE as i64);
}
