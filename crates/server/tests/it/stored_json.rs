//! JSON a person wrote and the server reads back must never take the process down. A saved
//! view's filter is free text in a synced row, read by the view list, the issue list and the
//! bulk update: here it nests far deeper than the parser allows (TRK-285).
use crate::support;

use model::*;
use protocol::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{server, text};
use sync_server::{AuthCtx, Scopes};
use uuid::Uuid;

/// Far past what stopped the old parser; the second still fits in a request's address.
const STORED: usize = 80;
const IN_ADDRESS: usize = 20;

/// Levels of nesting hidden in strings, each of them short enough to pass a depth limit that
/// is counted per string.
fn hostile_json(levels: usize) -> String {
    let mut nested = "1".to_string();
    for _ in 0..levels {
        let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    nested
}

/// Covers the parses that read bytes from outside: what an imported site answers, for one.
#[test]
fn parsing_deeply_nested_json_returns() {
    let hostile = hostile_json(STORED);
    let _ = serde_json::from_str::<J>(&hostile);
    let _ = serde_json::from_slice::<J>(hostile.as_bytes());
    let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(serde_json::from_str::<J>(&deep).is_err());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_hostile_view_filter_does_not_stop_the_server(pool: PgPool) {
    let accounts = pool.clone();
    let (srv, mail) = server(pool, |_| {}).await;
    let token = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&token), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws: Uuid = text(&ws["id"]).parse().unwrap();
    let owner: Uuid = sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1")
        .bind("ada@example.test")
        .fetch_one(&accounts)
        .await
        .unwrap();

    let hostile = hostile_json(STORED);
    let id = Uuid::now_v7();
    let view = View {
        id,
        owner_id: owner,
        team_id: None,
        name: "hostile".into(),
        filter: hostile.clone(),
        shared: true,
    };
    let ctx = AuthCtx {
        user_id: owner,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    let insert = Op::Insert {
        model: ModelKind::View,
        id,
        fields: view.to_fields(),
    };
    let written = srv
        .state
        .engine
        .mutate(&ctx, sync_server::testkit::tx(vec![insert]))
        .await
        .unwrap();
    assert!(matches!(written, ServerMsg::Ack { .. }), "{written:?}");

    // The view list reads the stored filter.
    let views = format!("/api/v1/views?workspace={ws}");
    let (s, j) = srv.call(Method::GET, &views, Some(&token), None).await;
    assert_eq!(s, 200, "{j}");
    // The bulk update reads it to pick issues.
    let bulk =
        json!({"workspace": ws, "view": "hostile", "patch": {"priority": 1}, "dry_run": true});
    let (s, j) = srv
        .call(
            Method::POST,
            "/api/v1/issues/bulk",
            Some(&token),
            Some(bulk),
        )
        .await;
    assert!(s < 500, "{s} {j}");
    // The issue list takes a filter of the same shape from its address.
    let listed = srv
        .http
        .get(format!("{}/workspaces/{ws}/issues", srv.base))
        .query(&[("filter", hostile_json(IN_ADDRESS))])
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert!(listed.status().as_u16() < 500, "{}", listed.status());
    // Still serving.
    let (s, j) = srv.call(Method::GET, &views, Some(&token), None).await;
    assert_eq!(s, 200, "{j}");
}
