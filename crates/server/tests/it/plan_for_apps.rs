//! What the desktop and phone apps read: their plan and credits, in credits, and nothing to
//! buy.
use crate::credits::{browser, shop, status};
use crate::support;

use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn the_apps_read_their_plan_and_credits_and_nothing_to_buy(pool: PgPool) {
    let (srv, _) = shop(pool, None).await;
    let (account, cookie) = browser(&srv, "mac@example.test").await;
    // The Mac app's sign-in: a bearer token of its own.
    let body = Some(json!({ "email": "mac@example.test" }));
    let (s, j) = srv.call(Method::POST, "/auth/dev-login", None, body).await;
    assert_eq!(s, 200, "{j}");
    let token = support::text(&j["session_token"]);
    sqlx::query(
        "INSERT INTO ai_wallets (account_id, period, bought_micro) VALUES ($1, '2000-01-01', 25000)",
    )
    .bind(account)
    .execute(&srv.state.pg)
    .await
    .unwrap();
    let (s, mine) = srv
        .call(Method::GET, "/me/billing", Some(&token), None)
        .await;
    assert_eq!(s, 200, "{mine}");
    assert_eq!(
        mine,
        json!({ "enabled": true, "plan": false, "seat": false, "seat_workspace_id": null,
                "member_since": null, "credits_left": 2, "monthly_credits": 0,
                "storage_used_bytes": 0, "storage_limit_bytes": 1_073_741_824_i64 })
    );
    // The browser is told the same, with what it needs to sell.
    let web = status(&srv, &cookie).await;
    for (name, value) in mine.as_object().unwrap() {
        assert_eq!(&web[name], value, "{name}");
    }
    let (s, _) = srv.call(Method::GET, "/me/billing", None, None).await;
    assert_eq!(s, 401);

    // A key made for an agent or a script is not told.
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&token), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    // The money limit's numbers are credits, and the settings say so.
    let path = format!("/workspaces/{}/ai", support::text(&ws["id"]));
    let (s, ai) = srv.call(Method::GET, &path, Some(&token), None).await;
    assert_eq!(s, 200, "{ai}");
    let limits = ai["settings"]["limits"].as_array().unwrap();
    let cost = limits
        .iter()
        .find(|l| l["key"] == "run_cost_cents")
        .unwrap();
    assert_eq!(cost["unit"], "credits", "{ai}");
    let path = format!("/workspaces/{}/tokens", support::text(&ws["id"]));
    let body = json!({"name": "script", "scopes": "read"});
    let (s, key) = srv
        .call(Method::POST, &path, Some(&token), Some(body))
        .await;
    assert_eq!(s, 200, "{key}");
    let key = support::text(&key["token"]);
    let (s, j) = srv.call(Method::GET, "/me/billing", Some(&key), None).await;
    assert_eq!(s, 403, "{j}");
}
