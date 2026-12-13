//! Where Stripe's pages send people back, and what they know of the buyer on arrival.
use crate::credits::web;
use crate::team_billing::{team, token};

use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// The page's address without the server's own.
fn after<'a>(form: &'a crate::selling::Form, field: &str) -> &'a str {
    let url = form[field].as_str();
    let path = url.find("://").map_or(0, |at| at + 3);
    &url[path + url[path..].find('/').unwrap()..]
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_person_comes_back_to_billing(pool: PgPool) {
    let team = team(pool).await;
    let owner = token(&team.shop, "buyer@example.test").await;
    let body = json!({ "name": "Zeta", "slug": "zeta", "team_name": "Eng", "team_key": "ENG" });
    let (s, zeta) = team
        .shop
        .srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{zeta}");
    let zeta = zeta["id"].as_str().unwrap();
    let pay = |query: String| {
        let (team, buy) = (&team, Some(json!({ "product": "credits" })));
        async move {
            let path = format!("/billing/checkout{query}");
            let cookie = &team.shop.cookie;
            let (s, j) = web(&team.shop.srv, Method::POST, &path, cookie, buy).await;
            assert_eq!(s, 200, "{j}");
            team.shop.stripe.opened.lock().unwrap().pop().unwrap()
        }
    };
    let page = pay(format!("?workspace={zeta}")).await;
    assert_eq!(
        after(&page, "success_url"),
        "/app/zeta/settings/billing?billing=added"
    );
    assert_eq!(after(&page, "cancel_url"), "/app/zeta/settings/billing");
    assert_eq!(page["customer_email"], "buyer@example.test");
    // None named, or one that is not theirs: a workspace of theirs all the same.
    for query in [String::new(), format!("?workspace={}", Uuid::now_v7())] {
        let page = pay(query).await;
        assert_eq!(after(&page, "cancel_url"), "/app/acme/settings/billing");
    }
    // The portal is there once something was bought.
    sqlx::query(
        "INSERT INTO billing_customers (account_id, customer_id) VALUES ($1, 'cus_1')
         ON CONFLICT (account_id) DO UPDATE SET customer_id = 'cus_1'",
    )
    .bind(team.owner)
    .execute(&team.shop.srv.state.pg)
    .await
    .unwrap();
    // With a customer, Stripe knows the email: it is not sent again.
    let page = pay(String::new()).await;
    assert_eq!(page["customer"], "cus_1");
    assert!(!page.contains_key("customer_email"));
    let path = format!("/billing/portal?workspace={zeta}");
    let (s, j) = web(&team.shop.srv, Method::POST, &path, &team.shop.cookie, None).await;
    assert_eq!(s, 200, "{j}");
    let portal = team.shop.stripe.portals.lock().unwrap().pop().unwrap();
    assert_eq!(
        after(&portal, "return_url"),
        "/app/zeta/settings/billing?billing=portal"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_team_purchase_comes_back_to_its_workspace(pool: PgPool) {
    let team = team(pool).await;
    let buy = Some(json!({ "seats": 2 }));
    assert_eq!(team.ask(Method::POST, "/checkout", buy).await.0, 200);
    let page = team.shop.stripe.opened.lock().unwrap()[0].clone();
    assert_eq!(
        after(&page, "success_url"),
        "/app/acme/settings/billing?billing=added"
    );
    assert_eq!(after(&page, "cancel_url"), "/app/acme/settings/billing");
    // The admin types the address the team's invoices go to.
    assert!(!page.contains_key("customer_email"));
    team.bought(2, 1).await;
    // A workspace with a team plan is not sold a second one.
    let again = team.ask(Method::POST, "/checkout", Some(json!({ "seats": 2 })));
    assert_eq!(again.await.0, 409);
    assert_eq!(team.shop.stripe.opened.lock().unwrap().len(), 1);
    assert_eq!(team.ask(Method::POST, "/portal", None).await.0, 200);
    let portal = team.shop.stripe.portals.lock().unwrap()[0].clone();
    assert_eq!(
        after(&portal, "return_url"),
        "/app/acme/settings/billing?billing=portal"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_apple_relay_address_is_not_filled_in(pool: PgPool) {
    let team = team(pool).await;
    sqlx::query("UPDATE accounts SET email = 'x1@privaterelay.appleid.com' WHERE id = $1")
        .bind(team.owner)
        .execute(&team.shop.srv.state.pg)
        .await
        .unwrap();
    let buy = Some(json!({ "product": "plan" }));
    let cookie = &team.shop.cookie;
    let (s, j) = web(
        &team.shop.srv,
        Method::POST,
        "/billing/checkout",
        cookie,
        buy,
    )
    .await;
    assert_eq!(s, 200, "{j}");
    let page = team.shop.stripe.opened.lock().unwrap()[0].clone();
    assert!(!page.contains_key("customer_email"));
    assert_eq!(
        after(&page, "success_url"),
        "/app/acme/settings/billing?billing=paid"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn someone_in_no_workspace_comes_back_to_the_app(pool: PgPool) {
    let shop = crate::selling::shop(pool).await;
    let buy = Some(json!({ "product": "credits" }));
    let (s, j) = web(
        &shop.srv,
        Method::POST,
        "/billing/checkout",
        &shop.cookie,
        buy,
    )
    .await;
    assert_eq!(s, 200, "{j}");
    let page = shop.stripe.opened.lock().unwrap()[0].clone();
    assert_eq!(after(&page, "cancel_url"), "/app/");
}
