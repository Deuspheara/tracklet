//! Erasing a person (real Postgres): nothing signs in as them afterwards, what is theirs alone
//! goes, what they wrote stays without their name, and no workspace loses its only owner.
use crate::support;

use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::operator::erase_account;
use sqlx::PgPool;
use support::*;
use sync_server::{testkit::system_ctx, transaction};
use uuid::Uuid;

async fn ok(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> J {
    let (status, answer) = srv.call(method.clone(), path, Some(token), body).await;
    assert_eq!(status, 200, "{method} {path}: {answer}");
    answer
}

async fn sign_in(srv: &Srv, email: &str) -> String {
    let (status, body) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({ "email": email })),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    text(&body["session_token"])
}

/// How many stored rows of `model` there are in the workspace.
async fn rows(pool: &PgPool, ws: &str, model: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM entities WHERE workspace_id = $1::uuid AND model = $2")
        .bind(ws)
        .bind(model)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_erased_person_cannot_sign_in_and_their_words_stay(pool: PgPool) {
    let (srv, _mail) = support::server(pool.clone(), |c| c.dev_auth = true).await;
    let ada = sign_in(&srv, "ada@erase.test").await;
    let made = ok(
        &srv,
        Method::POST,
        "/workspaces",
        &ada,
        Some(json!({ "name": "Erase", "slug": "erase", "team_name": "Engineering", "team_key": "ENG" })),
    )
    .await;
    let (ws, team) = (text(&made["id"]), text(&made["team_id"]));
    let invited = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{ws}/invitations"),
        &ada,
        Some(json!({ "email": "alan@erase.test", "role": 1, "team_id": team })),
    )
    .await;
    let alan = sign_in(&srv, "alan@erase.test").await;
    ok(
        &srv,
        Method::POST,
        "/invitations/accept",
        &alan,
        Some(json!({ "token": invited["token"] })),
    )
    .await;
    let me = ok(&srv, Method::GET, "/me", &alan, None).await;
    let alan_id = text(&me["id"]);

    // He writes where others read, keeps a favorite of his own and is told of an assignment.
    let issue = ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &alan,
        Some(json!({ "workspace": ws, "team": "ENG", "title": "Written by Alan" })),
    )
    .await;
    ok(
        &srv,
        Method::POST,
        &format!("/api/v1/issues/{}/comments", text(&issue["identifier"])),
        &alan,
        Some(json!({ "workspace": ws, "body": "his words" })),
    )
    .await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &ada,
        Some(
            json!({ "workspace": ws, "team": "ENG", "title": "For Alan", "assignee_id": alan_id }),
        ),
    )
    .await;
    let (alan_uuid, team_uuid): (Uuid, Uuid) = (alan_id.parse().unwrap(), team.parse().unwrap());
    let favorite = favorite_row_id(alan_uuid, 0, team_uuid);
    let pinned = Favorite {
        id: favorite,
        user_id: alan_uuid,
        kind: 0,
        target_id: team_uuid,
        label: String::new(),
        created_at: 0,
    };
    let ctx = system_ctx(ws.parse().unwrap(), alan_uuid);
    let insert = Op::Insert {
        model: ModelKind::Favorite,
        id: favorite,
        fields: pinned.to_fields(),
    };
    let done = srv
        .state
        .engine
        .mutate(&ctx, transaction(vec![insert]))
        .await;
    assert!(matches!(done, Ok(ServerMsg::Ack { .. })), "{done:?}");
    assert_eq!(rows(&pool, &ws, "favorite").await, 1);
    assert!(rows(&pool, &ws, "notification").await >= 1);

    // The only owner is refused, and nothing is touched.
    let report = erase_account(&srv.state, "ada@erase.test", false)
        .await
        .unwrap();
    assert!(
        report.iter().any(|l| l.contains("only owner")),
        "{report:?}"
    );
    let refused = erase_account(&srv.state, "ada@erase.test", true).await;
    assert!(refused.unwrap_err().to_string().contains("erase"));
    ok(&srv, Method::GET, "/me", &ada, None).await;

    // A dry run changes nothing.
    erase_account(&srv.state, "alan@erase.test", false)
        .await
        .unwrap();
    ok(&srv, Method::GET, "/me", &alan, None).await;

    erase_account(&srv.state, "Alan@erase.test", true)
        .await
        .unwrap();
    // His session is over, and there is no account to sign in to again.
    let (status, _) = srv.call(Method::GET, "/me", Some(&alan), None).await;
    assert_eq!(status, 401);
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts WHERE email = $1")
        .bind("alan@erase.test")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(accounts, 0);
    assert_eq!(rows(&pool, &ws, "notification").await, 0);
    assert_eq!(rows(&pool, &ws, "favorite").await, 0);
    assert!(
        erase_account(&srv.state, "alan@erase.test", true)
            .await
            .is_err()
    );

    // What he wrote stays, under no name, and nothing of the workspace names his address.
    let issues = ok(
        &srv,
        Method::GET,
        &format!(
            "/api/v1/issues/{}?workspace={ws}",
            text(&issue["identifier"])
        ),
        &ada,
        None,
    )
    .await;
    assert_eq!(issues["title"], "Written by Alan");
    assert_eq!(issues["comments"][0]["body"], "his words");
    assert_eq!(issues["comments"][0]["author"], "Deleted user");
    let (_, held) = srv
        .state
        .store
        .everything(ws.parse().unwrap())
        .await
        .unwrap();
    for row in held {
        let said = format!("{:?}", row.fields);
        assert!(!said.contains("alan@erase.test"), "{said}");
        assert!(
            row.model != ModelKind::Membership
                || row.id_field("user_id").map(|u| u.to_string()) != Some(alan_id.clone()),
            "{said}"
        );
    }
}
