//! Who is refused where: the role and token-scope answers of the guarded endpoints, word for word.
use crate::support::{Srv, replica, text};
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::S3Config;
use sqlx::PgPool;
use sync_server::{Store, testkit::system_ctx, transaction};
use uuid::Uuid;

async fn login(srv: &Srv, email: &str) -> String {
    let (s, j) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({ "email": email })),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    text(&j["session_token"])
}

async fn ok(srv: &Srv, method: Method, path: &str, tok: &str, body: J) -> J {
    let (s, j) = srv.call(method, path, Some(tok), Some(body)).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

async fn refused(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>, why: &str) {
    let (s, j) = srv.call(method.clone(), path, Some(tok), body).await;
    assert_eq!(
        (s, j["error"].as_str()),
        (403, Some(why)),
        "{method} {path}: {j}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn roles_and_token_scopes_are_refused_as_before(pool: PgPool) {
    let srv = replica(pool.clone(), |c| {
        c.dev_auth = true;
        // Storage must be configured for the download route; every call stops before reaching it.
        c.s3 = Some(S3Config {
            endpoint: "http://127.0.0.1:9".into(),
            access_key: "test".into(),
            secret_key: "test".into(),
            bucket: "test".into(),
        });
    })
    .await;
    let owner = login(&srv, "alice@example.com").await;
    let made = ok(
        &srv,
        Method::POST,
        "/workspaces",
        &owner,
        json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"}),
    )
    .await;
    let (ws, team) = (text(&made["id"]), text(&made["team_id"]));
    let base = format!("/workspaces/{ws}");

    let invite = json!({"email": "mel@example.com", "role": ROLE_MEMBER, "team_id": team});
    let inv = ok(
        &srv,
        Method::POST,
        &format!("{base}/invitations"),
        &owner,
        invite.clone(),
    )
    .await;
    let member = login(&srv, "mel@example.com").await;
    let accept = json!({"token": inv["token"]});
    ok(&srv, Method::POST, "/invitations/accept", &member, accept).await;
    let stranger = login(&srv, "eve@example.com").await;
    // A guest is in the workspace and still no member: agents are not theirs to look after.
    let invite_guest = json!({"email": "gus@example.com", "role": ROLE_GUEST, "team_id": team});
    let inv = ok(
        &srv,
        Method::POST,
        &format!("{base}/invitations"),
        &owner,
        invite_guest,
    )
    .await;
    let guest = login(&srv, "gus@example.com").await;
    let accept = json!({"token": inv["token"]});
    ok(&srv, Method::POST, "/invitations/accept", &guest, accept).await;
    let overview = format!("{base}/ai");
    refused(&srv, Method::GET, &overview, &guest, None, "members only").await;
    let list = format!("{base}/invitations");
    refused(&srv, Method::GET, &list, &guest, None, "admins only").await;

    let key = async |name: &str, scopes: &str| {
        let body = json!({"name": name, "scopes": scopes});
        let j = ok(&srv, Method::POST, &format!("{base}/tokens"), &owner, body).await;
        text(&j["token"])
    };
    // Both belong to the owner: only the scopes differ from the owner's own sign-in.
    let reads = key("reads", "read").await;
    // Write implies read, so no key can be asked for without it: blank one in the database.
    let blank = key("blank", "read").await;
    sqlx::query("UPDATE api_tokens SET scopes = '' WHERE name = 'blank'")
        .execute(&pool)
        .await
        .unwrap();

    let id = Uuid::now_v7();
    let agent = json!({"name": "bot", "team_ids": [team], "scopes": "read"});
    let guarded = [
        (Method::POST, format!("{base}/invitations"), Some(invite)),
        (Method::POST, format!("{base}/agents"), Some(agent)),
        (
            Method::PATCH,
            format!("{base}/agents/{id}"),
            Some(json!({"name": "bot"})),
        ),
        (Method::DELETE, format!("{base}/invitations/{id}"), None),
        (
            Method::POST,
            format!("{base}/invitations/{id}/link"),
            Some(json!({})),
        ),
    ];
    for (method, path, body) in guarded {
        for tok in [&member, &reads] {
            refused(
                &srv,
                method.clone(),
                &path,
                tok,
                body.clone(),
                "admins only",
            )
            .await;
        }
    }
    let list = format!("{base}/invitations");
    refused(&srv, Method::GET, &list, &member, None, "admins only").await;
    refused(&srv, Method::GET, &list, &blank, None, "admins only").await;
    assert_eq!(
        srv.call(Method::GET, &list, Some(&reads), None).await.0,
        200
    );
    for path in [&list, &format!("{base}/tokens")] {
        refused(
            &srv,
            Method::GET,
            path,
            &stranger,
            None,
            "not a member of this workspace",
        )
        .await;
    }
    let (tokens, token) = (format!("{base}/tokens"), format!("{base}/tokens/{id}"));
    refused(
        &srv,
        Method::GET,
        &tokens,
        &blank,
        None,
        "read scope required",
    )
    .await;
    refused(
        &srv,
        Method::DELETE,
        &token,
        &reads,
        None,
        "write scope required",
    )
    .await;

    let hooks = format!("{base}/webhooks");
    refused(&srv, Method::GET, &hooks, &member, None, "admins only").await;
    refused(
        &srv,
        Method::GET,
        &hooks,
        &reads,
        None,
        "sign in to manage webhooks",
    )
    .await;
    refused(&srv, Method::GET, &hooks, &blank, None, "admins only").await;
    let rest = "/api/v1/webhooks";
    refused(
        &srv,
        Method::GET,
        rest,
        &reads,
        None,
        "the `webhooks` scope is required",
    )
    .await;

    let ai = format!("{base}/ai");
    refused(
        &srv,
        Method::GET,
        &ai,
        &reads,
        None,
        "sign in to look after agents",
    )
    .await;

    let boot = format!("/sync/bootstrap?workspace={ws}&schema={SCHEMA_HASH}");
    refused(
        &srv,
        Method::GET,
        &boot,
        &blank,
        None,
        "read scope required",
    )
    .await;
    let teams = format!("/api/v1/teams?workspace={ws}");
    refused(
        &srv,
        Method::GET,
        &teams,
        &blank,
        None,
        "token lacks read scope",
    )
    .await;
    let preview = format!("/api/link-preview?workspace={ws}&url=https://example.com");
    refused(
        &srv,
        Method::GET,
        &preview,
        &blank,
        None,
        "token cannot read",
    )
    .await;
    let file = json!({"workspace": ws, "issue_id": id, "filename": "a.txt", "size": 1,
        "content_type": "text/plain"});
    let presign = "/api/attachments/presign";
    refused(
        &srv,
        Method::POST,
        presign,
        &reads,
        Some(file),
        "token cannot write",
    )
    .await;
    let download = format!("/api/attachments/{id}/url?workspace={ws}");
    refused(
        &srv,
        Method::GET,
        &download,
        &blank,
        None,
        "token cannot read",
    )
    .await;
}

/// Someone taken out of a workspace no longer finds it in their lists, and an invitation to a
/// workspace being deleted lets nobody in.
#[sqlx::test(migrations = "../../migrations")]
async fn a_left_or_closing_workspace_is_not_joined(pool: PgPool) {
    let srv = replica(pool.clone(), |c| c.dev_auth = true).await;
    let owner = login(&srv, "alice@example.com").await;
    let made = ok(
        &srv,
        Method::POST,
        "/workspaces",
        &owner,
        json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"}),
    )
    .await;
    let ws = Uuid::parse_str(made["id"].as_str().unwrap()).unwrap();
    let invite = |email: &str| json!({"email": email, "role": ROLE_MEMBER});
    let path = format!("/workspaces/{ws}/invitations");
    let inv = ok(&srv, Method::POST, &path, &owner, invite("mel@example.com")).await;
    let member = login(&srv, "mel@example.com").await;
    let accept = json!({"token": inv["token"]});
    ok(&srv, Method::POST, "/invitations/accept", &member, accept).await;
    let listed = async |path: &str| {
        let (s, j) = srv.call(Method::GET, path, Some(&member), None).await;
        assert_eq!(s, 200, "{path}: {j}");
        j["workspaces"].as_array().unwrap().len()
    };
    assert_eq!((listed("/me").await, listed("/api/v1/me").await), (1, 1));

    let mel: Uuid = sqlx::query_scalar("SELECT id FROM accounts WHERE email = 'mel@example.com'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let rows = srv
        .state
        .store
        .by_index(ws, ModelKind::Membership, "user_id", mel)
        .await
        .unwrap();
    let ops = rows
        .iter()
        .map(|r| protocol::Op::Delete {
            model: ModelKind::Membership,
            id: r.id,
        })
        .collect();
    srv.state
        .engine
        .mutate(&system_ctx(ws, Uuid::nil()), transaction(ops))
        .await
        .unwrap();
    assert_eq!((listed("/me").await, listed("/api/v1/me").await), (0, 0));

    let inv = ok(&srv, Method::POST, &path, &owner, invite("eve@example.com")).await;
    sqlx::query("UPDATE workspaces_index SET deleting_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    let late = login(&srv, "eve@example.com").await;
    let body = Some(json!({"token": inv["token"]}));
    let (s, j) = srv
        .call(Method::POST, "/invitations/accept", Some(&late), body)
        .await;
    assert_eq!(s, 400, "{j}");
}
