//! The nightly comparison with Stripe (real axum + Postgres, a stand-in that lists what Stripe
//! has): what a lost event left unpaid for is given, once, and nothing is taken away unless
//! Stripe says it is over.
use crate::credits::{invoice, now, spend, status};
use crate::selling::{Shop, shop};
use crate::support::{Srv, replica, server};
use crate::team_billing::{Team, team};

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, Uri},
};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::billing::{BillingConfig, MICRO_PER_CREDIT};
use server::billing_stripe::{Report, StripeConfig, reconcile, reconcile_within};
use server::integrations::alerts;
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// What Stripe has. It lists one item a page, so that every list takes several.
#[derive(Default)]
struct Books {
    subscriptions: Vec<J>,
    invoices: Vec<J>,
    payments: Vec<J>,
    sessions: Vec<J>,
    /// Requests whose address contains this fail.
    fails: Option<&'static str>,
    /// No request is answered.
    hangs: bool,
}

type Stripe = Arc<Mutex<Books>>;

async fn list(State(books): State<Stripe>, uri: Uri) -> (StatusCode, Json<J>) {
    if books.lock().unwrap().hangs {
        std::future::pending::<()>().await;
    }
    let books = books.lock().unwrap();
    if books
        .fails
        .is_some_and(|part| uri.to_string().contains(part))
    {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": {} })),
        );
    }
    let query: HashMap<String, String> =
        url::form_urlencoded::parse(uri.query().unwrap_or_default().as_bytes())
            .into_owned()
            .collect();
    let all: Vec<J> = match uri.path() {
        "/v1/subscriptions" => books.subscriptions.clone(),
        "/v1/checkout/sessions" => books.sessions.clone(),
        "/v1/invoices" => (books.invoices.iter())
            .filter(|i| {
                i["parent"]["subscription_details"]["subscription"] == query["subscription"]
            })
            .cloned()
            .collect(),
        "/v1/invoice_payments" => (books.payments.iter())
            .filter(|p| p["invoice"] == query["invoice"])
            .cloned()
            .collect(),
        _ => return (StatusCode::NOT_FOUND, Json(json!({ "error": {} }))),
    };
    let from = query.get("starting_after").map_or(0, |after| {
        1 + all.iter().position(|item| item["id"] == *after).unwrap()
    });
    let data: Vec<J> = all.iter().skip(from).take(1).cloned().collect();
    let more = all.len() > from + data.len();
    (
        StatusCode::OK,
        Json(json!({ "data": data, "has_more": more })),
    )
}

/// A stand-in for Stripe that lists `books`, and how the server is told to sell through it.
async fn stand_in() -> (BillingConfig, Stripe) {
    let books = Stripe::default();
    let app = Router::new().fallback(list).with_state(books.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let billing = BillingConfig::Stripe(StripeConfig {
        secret_key: "sk_test_x".into(),
        webhook_secret: "whsec_x".into(),
        price_plan: "price_plan".into(),
        price_pack: "price_pack".into(),
        price_seat: Some("price_seat".into()),
        outside_eu: None,
        api_url: url,
    });
    (billing, books)
}

/// A replica of the server whose Stripe is `books`: it shares the database with the one the
/// events go to.
async fn checker(pool: PgPool) -> (Srv, Stripe) {
    let (billing, books) = stand_in().await;
    let srv = replica(pool, |c| c.billing = billing).await;
    (srv, books)
}

const REPAIRED: Report = Report {
    repaired: 1,
    failed: false,
};
const NOTHING: Report = Report {
    repaired: 0,
    failed: false,
};

/// The person's subscription, as Stripe lists it.
fn own(account: Uuid, state: &str, cents: i64) -> J {
    json!({ "id": "sub_1", "customer": "cus_1", "status": state, "created": 100,
        "metadata": { "account_id": account },
        "items": { "data": [{ "price": { "unit_amount": cents, "currency": "eur" } }] } })
}

fn teams(ws: Uuid, state: &str, seats: i64) -> J {
    json!({ "id": "sub_team", "customer": "cus_team", "status": state, "created": 100,
        "metadata": { "workspace_id": ws },
        "items": { "data": [{ "id": "si_1", "quantity": seats,
            "price": { "unit_amount": 900, "currency": "eur" } }] } })
}

async fn plan(shop: &Shop) -> bool {
    status(&shop.srv, &shop.cookie).await["plan"]
        .as_bool()
        .unwrap()
}

async fn credits(shop: &Shop) -> i64 {
    status(&shop.srv, &shop.cookie).await["credits_left"]
        .as_i64()
        .unwrap()
}

/// The person pays for a month, and the server hears of it.
async fn bought(shop: &Shop) {
    let from = now() - 100;
    let price = (900, "eur");
    shop.subscription("e1", from, "active", from, price).await;
    shop.invoice_paid("in_1", from).await;
    assert!(plan(shop).await);
}

async fn kept(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT event_at, (SELECT count(*) FROM billing_invoices) FROM billing_customers",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_whose_events_were_lost_is_given_once(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let (check, books) = checker(pool.clone()).await;
    let from = now() - 100;
    {
        let mut books = books.lock().unwrap();
        books.subscriptions = vec![own(shop.account, "active", 900)];
        books.invoices = vec![invoice(shop.account, "sub_1", "in_1", from)];
        books.payments = vec![
            json!({ "id": "inpay_1", "invoice": "in_1", "status": "paid",
            "payment": { "type": "payment_intent", "payment_intent": "pi_sub" } }),
        ];
    }
    assert!(!plan(&shop).await);
    // What paid the invoice cannot be had yet: the plan is given all the same.
    books.lock().unwrap().fails = Some("invoice_payments");
    assert_eq!(reconcile(&check.state).await, REPAIRED);
    assert!(plan(&shop).await);
    books.lock().unwrap().fails = None;
    assert_eq!(reconcile(&check.state).await, REPAIRED, "the payment");
    let paid_with: Option<String> = sqlx::query_scalar("SELECT payment FROM billing_invoices")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(paid_with.as_deref(), Some("pi_sub"), "for a chargeback");

    spend(&shop.srv, shop.account, 5 * MICRO_PER_CREDIT).await;
    let left = credits(&shop).await;
    let before = kept(&pool).await;
    assert_eq!(reconcile(&check.state).await, NOTHING);
    assert_eq!(kept(&pool).await, before);

    // The events come after all, older than what was listed.
    let incomplete = own(shop.account, "incomplete", 900);
    shop.tell(
        "late_made",
        "customer.subscription.created",
        from,
        incomplete,
    )
    .await;
    shop.invoice_paid("in_1", from).await;
    assert!(plan(&shop).await);
    assert_eq!(credits(&shop).await, left, "no second allowance");

    // A renewal whose event is lost.
    books.lock().unwrap().invoices = vec![invoice(
        shop.account,
        "sub_1",
        "in_2",
        from + 40 * 24 * 3600,
    )];
    assert_eq!(reconcile(&check.state).await, REPAIRED);
    assert!(plan(&shop).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_team_plan_whose_events_were_lost_is_given_once(pool: PgPool) {
    let team = team(pool.clone()).await;
    let Team {
        shop, ws, owner, ..
    } = &team;
    let (ws, owner) = (*ws, *owner);
    let (check, books) = checker(pool.clone()).await;
    let (from, to) = (now() - 100, now() + 30 * 24 * 3600);
    let mut paid = invoice(owner, "sub_team", "in_t", from);
    paid["customer"] = json!("cus_team");
    paid["parent"]["subscription_details"]["metadata"] = json!({ "workspace_id": ws });
    paid["payment_intent"] = json!("pi_team");
    paid["lines"] = json!({ "data": [{ "quantity": 2, "amount": 1800,
        "period": { "start": from, "end": to } }] });
    {
        let mut books = books.lock().unwrap();
        books.subscriptions = vec![teams(ws, "active", 2)];
        books.invoices = vec![paid.clone()];
    }
    assert_eq!(reconcile(&check.state).await, REPAIRED);
    let told = async || team.ask(Method::GET, "", None).await.1;
    assert_eq!(told().await["running"], true);
    assert_eq!(told().await["seats"], 2);
    assert_eq!(team.give(owner).await, 200);

    spend(&shop.srv, owner, 5 * MICRO_PER_CREDIT).await;
    let pool_of = async || -> (i64, i64) {
        sqlx::query_as("SELECT pool_micro, spent_micro FROM billing_teams")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = pool_of().await;
    assert_eq!(before.1, 5 * MICRO_PER_CREDIT);
    shop.tell("late_paid", "invoice.paid", now(), paid).await;
    assert_eq!(reconcile(&check.state).await, NOTHING);
    assert_eq!(pool_of().await, before);

    // Stripe gave up on the payment, then got it: neither event arrived.
    for (state, running) in [("unpaid", false), ("active", true)] {
        books.lock().unwrap().subscriptions = vec![teams(ws, state, 2)];
        // Listed a second after the last news, as a later night is.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        assert_eq!(reconcile(&check.state).await, REPAIRED, "{state}");
        assert_eq!(told().await["running"], running);
        assert_eq!(told().await["payment_failed"], !running);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_news_of_a_failed_team_payment_is_noted_and_cuts_nothing(pool: PgPool) {
    let team = team(pool.clone()).await;
    let (check, books) = checker(pool).await;
    team.bought(1, 1).await;
    assert_eq!(team.give(team.owner).await, 200);
    let told = async || team.ask(Method::GET, "", None).await.1;
    let before = told().await;
    for (state, failed) in [("past_due", true), ("active", false)] {
        books.lock().unwrap().subscriptions = vec![teams(team.ws, state, 1)];
        // Listed a second after the last news, as a later night is.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        assert_eq!(reconcile(&check.state).await, REPAIRED, "{state}");
        let now = told().await;
        assert_eq!(now["payment_failed"], failed, "{state}");
        for key in ["running", "seats", "paid_seats", "paid_until", "holders"] {
            assert_eq!(now[key], before[key], "{state}: {key}");
        }
        assert_eq!(reconcile(&check.state).await, NOTHING, "{state}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_credit_pack_whose_event_was_lost_is_added_once(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let (check, books) = checker(pool).await;
    let session = json!({ "id": "cs_9", "client_reference_id": shop.account, "customer": "cus_1",
        "mode": "payment", "payment_status": "paid", "payment_intent": "pi_1",
        "amount_total": 900, "currency": "eur", "metadata": { "credits": "500" } });
    books.lock().unwrap().sessions = vec![
        json!({ "id": "cs_8", "mode": "payment", "payment_status": "unpaid" }),
        session.clone(),
    ];
    let before = credits(&shop).await;
    assert_eq!(reconcile(&check.state).await, REPAIRED);
    assert_eq!(credits(&shop).await, before + 500);
    shop.tell("late", "checkout.session.completed", now(), session)
        .await;
    assert_eq!(reconcile(&check.state).await, NOTHING);
    assert_eq!(credits(&shop).await, before + 500);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nothing_is_taken_from_a_list_that_did_not_arrive(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let (check, books) = checker(pool).await;
    bought(&shop).await;
    // Another server's, so that the list takes two pages.
    books.lock().unwrap().subscriptions = vec![
        own(shop.account, "canceled", 900),
        json!({ "id": "sub_elsewhere", "status": "active", "metadata": {} }),
    ];
    for fails in ["/v1/", "starting_after"] {
        books.lock().unwrap().fails = Some(fails);
        assert!(reconcile(&check.state).await.failed, "{fails}");
        assert!(plan(&shop).await, "{fails}");
    }
    books.lock().unwrap().fails = None;
    assert_eq!(reconcile(&check.state).await, REPAIRED);
    assert!(!plan(&shop).await);
    assert_eq!(reconcile(&check.state).await, NOTHING);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_what_stripe_calls_over_or_unpaid_ends_a_plan(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let (check, books) = checker(pool).await;
    bought(&shop).await;
    // A payment being retried, another price, and nothing listed at all.
    for listed in [
        vec![own(shop.account, "past_due", 900)],
        vec![own(shop.account, "active", 500)],
        vec![],
    ] {
        books.lock().unwrap().subscriptions = listed;
        assert_eq!(reconcile(&check.state).await, NOTHING);
        assert!(plan(&shop).await);
    }
    books.lock().unwrap().subscriptions = vec![own(shop.account, "unpaid", 900)];
    assert_eq!(reconcile(&check.state).await, REPAIRED);
    assert!(!plan(&shop).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_server_that_does_not_sell_asks_nothing(pool: PgPool) {
    let srv = replica(pool, |c| {
        c.billing = BillingConfig::Mock { accounts: vec![] }
    })
    .await;
    assert_eq!(reconcile(&srv.state).await, NOTHING);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_operator_is_mailed_once_a_day_while_the_comparison_keeps_failing(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let (billing, books) = stand_in().await;
    let (check, inbox) = server(pool.clone(), |c| {
        c.billing = billing;
        c.alert_email = Some("ops@example.test".into());
    })
    .await;
    bought(&shop).await;
    books.lock().unwrap().fails = Some("/v1/");
    let mut state = check.state.clone();
    let started = Instant::now();

    assert_eq!(alerts::check(&state, started).await.unwrap(), 0);
    assert!(reconcile(&state).await.failed);
    assert_eq!(alerts::check(&state, started).await.unwrap(), 1);
    let mailed = inbox.next().await;
    assert_eq!(mailed.to, "ops@example.test");
    assert!(
        mailed.body.contains("comparison of payments"),
        "{}",
        mailed.body
    );
    for private in [
        "cus_",
        "sub_",
        "sk_test",
        "whsec",
        &shop.account.to_string(),
    ] {
        assert!(!mailed.body.contains(private), "{private}");
    }

    // It fails again the same day: nothing more is sent.
    assert!(reconcile(&state).await.failed);
    assert_eq!(alerts::check(&state, started).await.unwrap(), 0);
    inbox.none().await;

    // Still failing a day later: told again.
    sqlx::query("UPDATE operator_alerts SET sent_at = now() - interval '25 hours'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(alerts::check(&state, started).await.unwrap(), 1);
    inbox.next().await;

    // With no address set it is only logged.
    Arc::make_mut(&mut state.cfg).alert_email = None;
    sqlx::query("UPDATE operator_alerts SET sent_at = NULL")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(alerts::check(&state, started).await.unwrap(), 1);
    inbox.none().await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_comparison_that_hangs_fails_and_the_operator_is_told(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let (billing, books) = stand_in().await;
    let (check, inbox) = server(pool, |c| {
        c.billing = billing;
        c.alert_email = Some("ops@example.test".into());
    })
    .await;
    bought(&shop).await;
    books.lock().unwrap().hangs = true;
    let started = Instant::now();

    // Given up well before a single request would be.
    let report = reconcile_within(&check.state, Duration::from_millis(500)).await;
    assert!(report.failed);
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(plan(&shop).await);
    assert_eq!(alerts::check(&check.state, started).await.unwrap(), 1);
    assert!(inbox.next().await.body.contains("comparison of payments"));
}
