//! A workspace's team plan (real axum + Postgres, a stand-in for Stripe): seats an admin buys
//! and gives, and what must not come out of moving them about.
use crate::credits::{browser, invoice, now, spend, status, web};
use crate::selling::{Shop, shop};

use reqwest::Method;
use serde_json::{Value as J, json};
use server::billing::MICRO_PER_CREDIT;
use sqlx::PgPool;
use std::sync::atomic::Ordering;
use uuid::Uuid;

/// A workspace whose owner is the shop's buyer, and a member of it.
pub(crate) struct Team {
    pub(crate) shop: Shop,
    pub(crate) ws: Uuid,
    pub(crate) owner: Uuid,
    bea: Uuid,
    bea_cookie: String,
}

pub(crate) async fn token(shop: &Shop, email: &str) -> String {
    let body = Some(json!({ "email": email }));
    let (s, j) = shop
        .srv
        .call(Method::POST, "/auth/dev-login", None, body)
        .await;
    assert_eq!(s, 200, "{j}");
    j["session_token"].as_str().unwrap().into()
}

pub(crate) async fn team(pool: PgPool) -> Team {
    let shop = shop(pool).await;
    let owner = token(&shop, "buyer@example.test").await;
    let body = json!({ "name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG" });
    let (s, made) = shop
        .srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{made}");
    let ws: Uuid = made["id"].as_str().unwrap().parse().unwrap();
    let invite = json!({ "email": "bea@example.test", "role": model::ROLE_MEMBER,
        "team_id": made["team_id"] });
    let path = format!("/workspaces/{ws}/invitations");
    let (s, invited) = shop
        .srv
        .call(Method::POST, &path, Some(&owner), Some(invite))
        .await;
    assert_eq!(s, 200, "{invited}");
    let (bea, bea_cookie) = browser(&shop.srv, "bea@example.test").await;
    let bea_token = token(&shop, "bea@example.test").await;
    let accept = Some(json!({ "token": invited["token"] }));
    let (s, j) = shop
        .srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&bea_token),
            accept,
        )
        .await;
    assert_eq!(s, 200, "{j}");
    Team {
        owner: shop.account,
        shop,
        ws,
        bea,
        bea_cookie,
    }
}

const DAY: i64 = 24 * 3600;

impl Team {
    pub(crate) async fn ask(&self, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let path = format!("/billing/team/{}{path}", self.ws);
        web(&self.shop.srv, method, &path, &self.shop.cookie, body).await
    }

    async fn seats(&self) -> J {
        let (s, j) = self.ask(Method::GET, "", None).await;
        assert_eq!(s, 200, "{j}");
        j
    }

    pub(crate) async fn give(&self, member: Uuid) -> u16 {
        let path = format!("/seats/{member}");
        self.ask(Method::PUT, &path, None).await.0
    }

    pub(crate) async fn take(&self, member: Uuid) {
        let path = format!("/seats/{member}");
        assert_eq!(self.ask(Method::DELETE, &path, None).await.0, 200);
    }

    async fn set_seats(&self, seats: i64) -> (u16, J) {
        let body = Some(json!({ "seats": seats }));
        self.ask(Method::PUT, "/seats", body).await
    }

    /// News of the team's subscription.
    async fn subscription(&self, id: &str, at: i64, seats: i64) {
        let object = json!({ "id": "sub_team", "customer": "cus_team", "status": "active",
            "metadata": { "workspace_id": self.ws },
            "items": { "data": [{ "id": "si_1", "quantity": seats,
                "price": { "unit_amount": 900, "currency": "eur" } }] } });
        self.shop
            .tell(id, "customer.subscription.updated", at, object)
            .await;
    }

    /// The paid period ends sooner by `seconds`, as if that much time had gone by.
    async fn later(&self, pool: &PgPool, seconds: i64) {
        sqlx::query(
            "UPDATE billing_teams
             SET period_start = period_start - $1, period_end = period_end - $1",
        )
        .bind(seconds)
        .execute(pool)
        .await
        .unwrap();
    }

    /// News that a charge for going to `seats` seats within the period ending at `to` is paid.
    async fn increase_paid(&self, id: &str, seats: i64, to: i64) {
        let mut object = invoice(self.owner, "sub_team", id, now());
        object["customer"] = json!("cus_team");
        object["billing_reason"] = json!("subscription_update");
        object["parent"]["subscription_details"]["metadata"] = json!({ "workspace_id": self.ws });
        let period = json!({ "start": now(), "end": to });
        object["lines"] = json!({ "data": [
            { "quantity": seats - 1, "amount": -300, "period": period },
            { "quantity": seats, "amount": 600, "period": period }] });
        let event = format!("paid_{id}");
        self.shop.tell(&event, "invoice.paid", now(), object).await;
    }

    /// News that the invoice for `seats` seats from `from` to `to` is paid.
    async fn invoice_paid(&self, id: &str, seats: i64, from: i64, to: i64) {
        let mut object = invoice(self.owner, "sub_team", id, from);
        object["customer"] = json!("cus_team");
        object["parent"]["subscription_details"]["metadata"] = json!({ "workspace_id": self.ws });
        object["lines"] = json!({ "data": [
            { "quantity": seats, "period": { "start": from, "end": to } }] });
        let event = format!("paid_{id}");
        self.shop.tell(&event, "invoice.paid", now(), object).await;
    }

    /// Seats bought and paid for, in a period that began `ago` days before now.
    pub(crate) async fn bought(&self, seats: i64, ago: i64) -> i64 {
        let from = now() - ago * DAY;
        self.shop.stripe.set("sub_team", "active");
        self.subscription("s1", 100, seats).await;
        self.invoice_paid("in_1", seats, from, from + 30 * DAY)
            .await;
        from
    }

    async fn of(&self, cookie: &str) -> (bool, bool, i64) {
        let j = status(&self.shop.srv, cookie).await;
        (
            j["plan"].as_bool().unwrap(),
            j["seat"].as_bool().unwrap(),
            j["credits_left"].as_i64().unwrap(),
        )
    }

    async fn bea(&self) -> (bool, bool, i64) {
        self.of(&self.bea_cookie).await
    }

    async fn owner(&self) -> (bool, bool, i64) {
        self.of(&self.shop.cookie).await
    }
}

const NONE: (bool, bool, i64) = (false, false, 0);

#[sqlx::test(migrations = "../../migrations")]
async fn what_is_paid_for_is_told_apart_from_the_number_of_seats(pool: PgPool) {
    let team = team(pool).await;
    team.bought(3, 1).await;
    assert_eq!(team.set_seats(1).await.0, 200);
    let told = team.seats().await;
    assert_eq!(
        (&told["seats"], &told["paid_seats"]),
        (&json!(1), &json!(3))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_buys_seats_and_gives_them_to_members(pool: PgPool) {
    let team = team(pool).await;
    let path = format!("/billing/team/{}", team.ws);
    let (s, _) = web(&team.shop.srv, Method::GET, &path, &team.bea_cookie, None).await;
    assert_eq!(s, 403, "a member is not an admin");

    let buy = Some(json!({ "seats": 2 }));
    assert_eq!(team.ask(Method::POST, "/checkout", buy).await.0, 200);
    let page = team.shop.stripe.opened.lock().unwrap()[0].clone();
    assert_eq!(page["line_items[0][price]"], "price_seat");
    assert_eq!(page["line_items[0][quantity]"], "2");
    assert_eq!(page["name_collection[business][enabled]"], "true");
    assert_eq!(page["tax_id_collection[enabled]"], "true");
    assert_eq!(
        page["subscription_data[metadata][workspace_id]"],
        team.ws.to_string()
    );
    assert!(!page.contains_key("customer"), "never a person's customer");

    // Nothing is given before the invoice is paid.
    team.subscription("s1", 100, 2).await;
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.bea().await, NONE);
    let from = now() - DAY;
    team.invoice_paid("in_1", 2, from, from + 30 * DAY).await;
    assert_eq!(team.bea().await, (true, true, 400));
    assert_eq!(team.owner().await, NONE, "no seat, so free");

    assert_eq!(team.give(Uuid::new_v4()).await, 404);
    assert_eq!(team.give(team.owner).await, 200);
    let (other, _) = browser(&team.shop.srv, "out@example.test").await;
    assert_eq!(team.give(other).await, 404);
    let seats = team.seats().await;
    assert_eq!(seats["seats"], 2);
    assert_eq!(seats["holders"], json!([team.bea, team.owner]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn someone_with_a_seat_is_not_sold_the_plan_too(pool: PgPool) {
    let team = team(pool).await;
    team.bought(1, 1).await;
    assert_eq!(team.give(team.owner).await, 200);
    let buy = Some(json!({ "product": "plan" }));
    let (s, j) = web(
        &team.shop.srv,
        Method::POST,
        "/billing/checkout",
        &team.shop.cookie,
        buy,
    )
    .await;
    assert_eq!(s, 409, "{j}");
    assert!(team.shop.stripe.opened.lock().unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_removed_member_gives_the_seat_back(pool: PgPool) {
    let team = team(pool.clone()).await;
    team.bought(1, 1).await;
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.give(team.owner).await, 409, "every seat is taken");
    let membership: Uuid = sqlx::query_scalar(
        "SELECT id FROM entity_refs
         WHERE workspace_id = $1 AND model = 'membership' AND field = 'user_id' AND value = $2
             AND NOT EXISTS (SELECT 1 FROM entity_refs t
                 WHERE t.id = entity_refs.id AND t.field = 'team_id')",
    )
    .bind(team.ws)
    .bind(team.bea)
    .fetch_one(&pool)
    .await
    .unwrap();
    let writes = json!({ "writes": [
        { "action": "delete", "model": "membership", "id": membership }] });
    let path = format!("/workspaces/{}/records", team.ws);
    let cookie = &team.shop.cookie;
    let (s, j) = web(&team.shop.srv, Method::POST, &path, cookie, Some(writes)).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(team.bea().await, NONE);
    assert_eq!(team.seats().await["holders"], json!([]));
    assert_eq!(team.give(team.owner).await, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn more_seats_are_paid_at_once_and_fewer_give_nothing_back(pool: PgPool) {
    let team = team(pool).await;
    team.bought(2, 1).await;
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(team.set_seats(1).await.0, 409, "two hold a seat");

    // The charge waits for the payer: the number stays.
    team.shop.stripe.charges_wait.store(true, Ordering::SeqCst);
    let (s, j) = team.set_seats(3).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["pay_url"], "https://pay.example.test/invoice");
    assert_eq!(team.seats().await["seats"], 2);
    assert!(team.shop.stripe.voided.lock().unwrap().is_empty());
    // The card is refused: it is said so, and the charge is dropped.
    team.shop.stripe.card_declined.store(true, Ordering::SeqCst);
    let (s, j) = team.set_seats(3).await;
    assert_eq!(s, 409, "{j}");
    assert_eq!(j["error"], "the payment for more seats was declined");
    assert_eq!(*team.shop.stripe.voided.lock().unwrap(), ["in_wait"]);
    assert_eq!(team.seats().await["seats"], 2);
    team.shop.stripe.charges_wait.store(false, Ordering::SeqCst);
    let (s, j) = team.set_seats(3).await;
    assert_eq!((s, &j["pay_url"]), (200, &J::Null), "{j}");
    assert_eq!(team.seats().await["seats"], 3);
    let asked = team.shop.stripe.updated.lock().unwrap()[2].clone();
    assert_eq!(asked["items[0][id]"], "si_1");
    assert_eq!(asked["proration_behavior"], "always_invoice");
    assert_eq!(asked["payment_behavior"], "pending_if_incomplete");

    // Fewer, and back to what was paid for: nothing is charged.
    assert_eq!(team.set_seats(2).await.0, 200);
    assert_eq!(team.set_seats(3).await.0, 200);
    for asked in &team.shop.stripe.updated.lock().unwrap()[3..] {
        assert_eq!(asked["proration_behavior"], "none");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn moving_a_seat_does_not_make_more_credit(pool: PgPool) {
    let team = team(pool).await;
    let from = team.bought(1, 1).await;
    assert_eq!(team.give(team.bea).await, 200);
    spend(&team.shop.srv, team.bea, 300 * MICRO_PER_CREDIT).await;
    team.take(team.bea).await;
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(team.owner().await, (true, true, 100));
    spend(&team.shop.srv, team.owner, 100 * MICRO_PER_CREDIT).await;
    team.take(team.owner).await;
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.bea().await, (true, true, 0));
    // The next paid period starts again.
    let next = from + 30 * DAY;
    team.invoice_paid("in_2", 1, next, next + 30 * DAY).await;
    assert_eq!(team.bea().await, (true, true, 400));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_seat_added_midway_brings_its_share_of_the_month(pool: PgPool) {
    let team = team(pool.clone()).await;
    team.bought(1, 15).await;
    assert_eq!(team.set_seats(2).await.0, 200);
    let pool_credits: i64 = sqlx::query_scalar("SELECT pool_micro / $1 FROM billing_teams")
        .bind(MICRO_PER_CREDIT)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!((599..=600).contains(&pool_credits), "{pool_credits}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_person_with_their_own_plan_keeps_it_beside_a_seat(pool: PgPool) {
    let team = team(pool).await;
    let from = now() - DAY;
    let price = (900, "eur");
    team.shop
        .subscription("own", 50, "active", from, price)
        .await;
    team.shop.invoice_paid("in_own", from).await;
    team.bought(1, 1).await;
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(team.owner().await, (true, true, 400));
    spend(&team.shop.srv, team.owner, 100 * MICRO_PER_CREDIT).await;
    team.take(team.owner).await;
    assert_eq!(team.owner().await, (true, false, 300));
    // Their own spending took nothing from the workspace's share.
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.bea().await, (true, true, 400));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_disputed_team_payment_suspends_the_seats_and_a_lost_one_cancels(pool: PgPool) {
    let team = team(pool).await;
    team.bought(1, 1).await;
    assert_eq!(team.give(team.bea).await, 200);
    team.shop.paid_with("in_1", "pi_team").await;
    let at = now();
    team.shop
        .dispute("d1", "funds_withdrawn", at, "pi_team")
        .await;
    assert_eq!(team.bea().await, NONE);
    team.shop.closed("d2", "pi_team", "lost").await;
    assert!(team.shop.stripe.cancelled("sub_team").await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deleted_workspace_is_charged_no_more(pool: PgPool) {
    let team = team(pool).await;
    team.bought(1, 1).await;
    assert_eq!(team.give(team.bea).await, 200);
    server::erase_workspace::erase(&team.shop.srv.state, team.ws)
        .await
        .unwrap();
    assert_eq!(team.bea().await, NONE);
    let queued: Vec<String> =
        sqlx::query_scalar("SELECT target FROM billing_cancellations ORDER BY target")
            .fetch_all(&team.shop.srv.state.pg)
            .await
            .unwrap();
    assert_eq!(queued, ["cus_team", "sub_team"]);
}

async fn credit_pool(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT pool_micro / $1 FROM billing_teams")
        .bind(MICRO_PER_CREDIT)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn seats_do_not_change_while_a_renewal_is_unpaid(pool: PgPool) {
    let team = team(pool.clone()).await;
    let from = team.bought(2, 29).await;
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.set_seats(1).await.0, 200);
    team.later(&pool, DAY + 60).await;
    let asked = team.shop.stripe.updated.lock().unwrap().len();
    let (s, j) = team.set_seats(2).await;
    assert_eq!(s, 409, "{j}");
    assert_eq!(team.shop.stripe.updated.lock().unwrap().len(), asked);
    // The renewal is paid, for one seat: changes are taken again, and charged.
    let next = from + 29 * DAY - 60;
    team.invoice_paid("in_2", 1, next, next + 30 * DAY).await;
    assert_eq!(team.set_seats(2).await.0, 200);
    let asked = team
        .shop
        .stripe
        .updated
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(asked["proration_behavior"], "always_invoice");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_number_of_seats_that_was_not_paid_for_seats_nobody_more(pool: PgPool) {
    let team = team(pool.clone()).await;
    team.bought(1, 1).await;
    team.subscription("s2", 200, 2).await;
    assert_eq!(team.give(team.bea).await, 200);
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(team.bea().await, (true, true, 400));
    assert_eq!(team.owner().await, NONE);
    assert_eq!(credit_pool(&pool).await, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_increase_confirmed_later_counts_once_its_charge_is_paid(pool: PgPool) {
    let team = team(pool.clone()).await;
    let from = team.bought(1, 15).await;
    assert_eq!(team.give(team.bea).await, 200);
    team.shop.stripe.charges_wait.store(true, Ordering::SeqCst);
    assert_eq!(team.set_seats(2).await.0, 200);
    team.increase_paid("in_up", 2, from + 30 * DAY).await;
    team.subscription("s2", 200, 2).await;
    assert_eq!(team.give(team.owner).await, 200);
    assert_eq!(team.owner().await, (true, true, 400));
    let credits = credit_pool(&pool).await;
    assert!((599..=600).contains(&credits), "{credits}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_late_invoice_of_an_old_subscription_leaves_the_seats_on(pool: PgPool) {
    let team = team(pool).await;
    let from = team.bought(1, 10).await;
    assert_eq!(team.give(team.bea).await, 200);
    let paid = |subscription: &str, id: &str, at: i64| {
        let mut object = invoice(team.owner, subscription, id, at);
        object["customer"] = json!("cus_team");
        object["parent"]["subscription_details"]["metadata"] = json!({ "workspace_id": team.ws });
        object["lines"] = json!({ "data": [
            { "quantity": 1, "period": { "start": at, "end": at + 30 * DAY } }] });
        object
    };
    let renewed = json!({ "id": "sub_new", "customer": "cus_team", "status": "active",
        "metadata": { "workspace_id": team.ws },
        "items": { "data": [{ "id": "si_2", "quantity": 1,
            "price": { "unit_amount": 900, "currency": "eur" } }] } });
    let shop = &team.shop;
    shop.tell("n1", "customer.subscription.updated", 500, renewed)
        .await;
    let new = paid("sub_new", "in_new", now() - DAY);
    shop.tell("p_new", "invoice.paid", now(), new).await;
    assert_eq!(team.bea().await, (true, true, 400));
    let old = paid("sub_team", "in_old", from);
    shop.tell("p_old", "invoice.paid", now(), old).await;
    assert_eq!(team.bea().await, (true, true, 400));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_late_invoice_of_an_old_subscription_leaves_an_own_plan_on(pool: PgPool) {
    let shop = shop(pool).await;
    let renewed = json!({ "id": "sub_new", "customer": "cus_own", "status": "active",
        "metadata": { "account_id": shop.account },
        "items": { "data": [{ "price": { "unit_amount": 900, "currency": "eur" } }] } });
    shop.tell("n1", "customer.subscription.updated", 500, renewed)
        .await;
    let paid = |subscription: &str, id: &str, at: i64| {
        let mut object = invoice(shop.account, subscription, id, at);
        object["customer"] = json!("cus_own");
        object
    };
    let new = paid("sub_new", "in_new", now() - DAY);
    shop.tell("p_new", "invoice.paid", now(), new).await;
    spend(&shop.srv, shop.account, 100 * MICRO_PER_CREDIT).await;
    let old = paid("sub_old", "in_old", now() - 40 * DAY);
    shop.tell("p_old", "invoice.paid", now(), old).await;
    let j = status(&shop.srv, &shop.cookie).await;
    assert_eq!(
        (&j["plan"], &j["credits_left"]),
        (&json!(true), &json!(300)),
        "{j}"
    );
}

/// The numbers of seats Stripe was told, in order.
fn told(team: &Team) -> Vec<String> {
    let updated = team.shop.stripe.updated.lock().unwrap();
    updated
        .iter()
        .map(|form| form["items[0][quantity]"].clone())
        .collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failed_increase_does_not_raise_the_next_bill(pool: PgPool) {
    let team = team(pool).await;
    team.bought(10, 1).await;
    assert_eq!(team.set_seats(1).await.0, 200);
    // Past what was paid, in one go: nothing is sent, so the next invoice stays at one seat.
    team.shop.stripe.charges_wait.store(true, Ordering::SeqCst);
    let (s, j) = team.set_seats(11).await;
    assert_eq!(s, 409, "{j}");
    assert_eq!(told(&team), ["1"]);
    // The admin takes the paid seats back, then adds: the charge may fail and Stripe keeps ten,
    // the number they chose.
    assert_eq!(team.set_seats(10).await.0, 200);
    assert_eq!(team.set_seats(11).await.0, 200);
    assert_eq!(told(&team), ["1", "10", "11"]);
    assert_eq!(team.seats().await["seats"], 10);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_increase_whose_invoice_is_not_in_yet_is_not_charged_again(pool: PgPool) {
    let team = team(pool).await;
    team.bought(1, 1).await;
    // Stripe already has two seats; the news that they were paid for is still on its way.
    team.subscription("s2", 200, 2).await;
    assert_eq!(team.set_seats(2).await.0, 200);
    assert_eq!(team.set_seats(3).await.0, 409);
    assert_eq!(told(&team), Vec::<String>::new());
}
