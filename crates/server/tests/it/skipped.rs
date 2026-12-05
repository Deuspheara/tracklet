//! A connection's page shows admins what it could not apply (TRK-232): the latest skipped items of
//! `sync_dead_letters`, newest first, each with when and why, and only that connection's own.
use crate::support;

use connectors::fake::sentry::{CLIENT_ID, CLIENT_SECRET, FakeSentry, SLUG};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::SentryConfig;
use sqlx::PgPool;
use support::{server, text};
use uuid::Uuid;

async fn connection(pool: &PgPool, ws: Uuid, external: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, 'sentry', $3, $3, $2)",
    )
    .bind(id)
    .bind(ws)
    .bind(external)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn skip(pool: &PgPool, connection: Uuid, what: &str, problem: &str, secs_ago: i32) {
    sqlx::query(
        "INSERT INTO sync_dead_letters (connection_id, what, problem, created_at)
         VALUES ($1, $2, $3, now() - make_interval(secs => $4))",
    )
    .bind(connection)
    .bind(what)
    .bind(problem)
    .bind(secs_ago as f64)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn admins_see_the_latest_skipped_alerts_of_each_connection(pool: PgPool) {
    let fake = FakeSentry::start().await.unwrap();
    let url = fake.url.clone();
    let (srv, mail) = server(pool.clone(), |c| {
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
        c.sentry = Some(SentryConfig {
            url: url.clone(),
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            slug: SLUG.into(),
            link_url: None,
            regions: vec![],
        });
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws: Uuid = text(&ws["id"]).parse().unwrap();

    let acme = connection(&pool, ws, "acme-org").await;
    let other = connection(&pool, ws, "other-org").await;
    skip(
        &pool,
        acme,
        "alert \"Errors\" on project web",
        "no team TRX",
        120,
    )
    .await;
    skip(
        &pool,
        acme,
        "alert \"High error rate\" on project api",
        "team ENG doesn't take project api",
        10,
    )
    .await;
    for n in 0..25 {
        skip(
            &pool,
            other,
            &format!("delivery {n}"),
            "settings missing",
            1_000 + n,
        )
        .await;
    }

    let path = format!("/workspaces/{ws}/integrations/sentry");
    let (s, status) = srv.call(Method::GET, &path, Some(&owner), None).await;
    assert_eq!(s, 200, "{status}");
    let of = |id: Uuid| -> J {
        status["connections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == json!(id.to_string()))
            .unwrap()["skipped"]
            .clone()
    };
    let shown = of(acme);
    let shown = shown.as_array().unwrap();
    assert_eq!(shown.len(), 2, "only this connection's");
    assert_eq!(shown[0]["what"], "alert \"High error rate\" on project api");
    assert_eq!(shown[0]["problem"], "team ENG doesn't take project api");
    assert_eq!(shown[1]["problem"], "no team TRX");
    let (newer, older) = (
        shown[0]["at"].as_i64().unwrap(),
        shown[1]["at"].as_i64().unwrap(),
    );
    assert!(
        newer > older + 100_000,
        "newest first, in ms: {newer} {older}"
    );
    assert_eq!(
        shown[0].as_object().unwrap().len(),
        3,
        "when, what and why only"
    );
    // Many: only the latest 20, newest first.
    let many = of(other);
    let many = many.as_array().unwrap();
    assert_eq!(many.len(), 20);
    assert_eq!(many[0]["what"], "delivery 0");
    assert_eq!(many[19]["what"], "delivery 19");
}
