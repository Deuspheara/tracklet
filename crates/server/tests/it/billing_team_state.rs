//! What the billing screens are told of a seat and of a team's failed payment.
use crate::credits::status;
use crate::team_billing::{Team, team};

use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;

/// News that the team's subscription is now `state`.
async fn now_is(team: &Team, id: &str, at: i64, state: &str) {
    let object = json!({ "id": "sub_team", "customer": "cus_team", "status": state,
        "metadata": { "workspace_id": team.ws },
        "items": { "data": [{ "id": "si_1", "quantity": 1,
            "price": { "unit_amount": 900, "currency": "eur" } }] } });
    let kind = match state {
        "canceled" => "customer.subscription.deleted",
        _ => "customer.subscription.updated",
    };
    team.shop.tell(id, kind, at, object).await;
}

/// Whether the team plan runs, and whether its payment failed.
async fn told(team: &Team) -> (J, J) {
    let (s, j) = team.ask(Method::GET, "", None).await;
    assert_eq!(s, 200, "{j}");
    (j["running"].clone(), j["payment_failed"].clone())
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failed_team_payment_is_told_until_it_recovers(pool: PgPool) {
    let team = team(pool).await;
    assert_eq!(told(&team).await, (json!(false), json!(false)));
    team.bought(1, 1).await;
    assert_eq!(told(&team).await, (json!(true), json!(false)));
    for (at, state) in [(200, "past_due"), (300, "unpaid")] {
        now_is(&team, state, at, state).await;
        assert_eq!(told(&team).await, (json!(false), json!(true)), "{state}");
    }
    // Late news changes nothing.
    now_is(&team, "late", 250, "active").await;
    assert_eq!(told(&team).await, (json!(false), json!(true)));
    now_is(&team, "paid_again", 400, "active").await;
    assert_eq!(told(&team).await, (json!(true), json!(false)));
    // A plan that is over is not one whose payment is waited for.
    now_is(&team, "failed_again", 500, "past_due").await;
    now_is(&team, "over", 600, "canceled").await;
    assert_eq!(told(&team).await, (json!(false), json!(false)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_workspace_that_gives_the_seat_is_named(pool: PgPool) {
    let team = team(pool).await;
    let seen = async || status(&team.shop.srv, &team.shop.cookie).await;
    let named = async || seen().await["seat_workspace_id"].clone();
    team.bought(1, 1).await;
    assert_eq!(named().await, J::Null);
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(named().await, json!(team.ws));
    team.take(team.owner).await;
    assert_eq!(named().await, J::Null);
}
