//! The day a paying person became one, as their billing status tells it.
use crate::credits::{invoice, now, status};
use crate::team_billing::team;

use serde_json::{Value as J, json};
use sqlx::PgPool;

const DAY: i64 = 24 * 3600;

#[sqlx::test(migrations = "../../migrations")]
async fn a_member_since_the_first_paid_period_or_the_seat(pool: PgPool) {
    let team = team(pool.clone()).await;
    let shop = &team.shop;
    let since = async || status(&shop.srv, &shop.cookie).await["member_since"].clone();
    assert_eq!(since().await, J::Null);
    let (first, second) = (now() - 40 * DAY, now() - 10 * DAY);
    shop.subscription("own", 50, "active", first, (900, "eur"))
        .await;
    shop.invoice_paid("own_1", first).await;
    shop.invoice_paid("own_2", second).await;
    // A subscription that is over does not count.
    let old = invoice(shop.account, "sub_0", "in_0", first - 90 * DAY);
    shop.tell("paid_in_0", "invoice.paid", now(), old).await;
    assert_eq!(since().await, json!(first));

    // Beside a seat: the earlier of the two.
    team.bought(2, 1).await;
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(since().await, json!(first));
    let given: i64 = sqlx::query_scalar(
        "UPDATE billing_seats SET given_at = given_at - interval '100 days'
         RETURNING floor(extract(epoch FROM given_at))::bigint",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(since().await, json!(given));

    // A seat alone.
    sqlx::query("DELETE FROM billing_entitlements WHERE account_id = $1")
        .bind(team.owner)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(since().await, json!(given));
    team.take(team.owner).await;
    assert_eq!(since().await, J::Null);
}
